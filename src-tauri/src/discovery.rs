use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

use crate::cloudflare::types::AccountSnapshot;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveredApp {
    pub id: String,
    pub account_id: String,
    pub account_name: String,
    pub name: String,
    pub kind: String, // "worker_app" | "standalone"
    pub workers: Vec<String>,
    pub d1_databases: Vec<String>,
    pub r2_buckets: Vec<String>,
    pub kv_namespaces: Vec<String>,
    pub zones: Vec<String>,
    pub domains: Vec<String>,
}

/// Maps resource keys `(resource_type, resource_name_or_id)` to `(app_id, app_name)`.
pub type ResourceAppMap = HashMap<(String, String), (String, String)>;

pub fn discover_apps(snapshot: &AccountSnapshot) -> (Vec<DiscoveredApp>, ResourceAppMap) {
    let mut apps = Vec::new();
    let mut resource_map: ResourceAppMap = HashMap::new();

    let mut assigned_d1: HashSet<String> = HashSet::new();
    let mut assigned_r2: HashSet<String> = HashSet::new();
    let mut assigned_kv: HashSet<String> = HashSet::new();
    let mut assigned_zones: HashSet<String> = HashSet::new();

    let d1_by_uuid: HashMap<&str, &str> = snapshot
        .d1_databases
        .iter()
        .map(|d| (d.uuid.as_str(), d.name.as_str()))
        .collect();

    let kv_by_id: HashMap<&str, &str> = snapshot
        .kv_namespaces
        .iter()
        .map(|k| (k.id.as_str(), k.title.as_str()))
        .collect();

    for worker in &snapshot.workers {
        let app_id = format!("{}:{}", snapshot.account.id, worker.name);
        let app_name = worker.name.clone();

        let mut d1_names = Vec::new();
        let mut r2_names = Vec::new();
        let mut kv_names = Vec::new();
        let mut zone_names = Vec::new();

        resource_map.insert(
            ("worker".to_string(), worker.name.clone()),
            (app_id.clone(), app_name.clone()),
        );

        for binding in &worker.bindings {
            if binding.binding_type == "d1" {
                if let Some(res_id) = &binding.resource_id {
                    if let Some(d1_name) = d1_by_uuid.get(res_id.as_str()) {
                        let d1_name_str = (*d1_name).to_string();
                        if !d1_names.contains(&d1_name_str) {
                            d1_names.push(d1_name_str.clone());
                        }
                        assigned_d1.insert(res_id.clone());
                        resource_map.insert(
                            ("d1".to_string(), res_id.clone()),
                            (app_id.clone(), app_name.clone()),
                        );
                    }
                }
            } else if binding.binding_type == "r2_bucket" {
                if let Some(bucket) = &binding.bucket_name {
                    if !r2_names.contains(bucket) {
                        r2_names.push(bucket.clone());
                    }
                    assigned_r2.insert(bucket.clone());
                    resource_map.insert(
                        ("r2".to_string(), bucket.clone()),
                        (app_id.clone(), app_name.clone()),
                    );
                }
            } else if binding.binding_type == "kv_namespace" {
                if let Some(res_id) = &binding.resource_id {
                    let kv_title = kv_by_id
                        .get(res_id.as_str())
                        .copied()
                        .unwrap_or(&binding.name)
                        .to_string();
                    if !kv_names.contains(&kv_title) {
                        kv_names.push(kv_title);
                    }
                    assigned_kv.insert(res_id.clone());
                    resource_map.insert(
                        ("kv".to_string(), res_id.clone()),
                        (app_id.clone(), app_name.clone()),
                    );
                }
            }
        }

        // Correlate zones whose apex domain matches any of the worker's custom domains
        for domain in &worker.custom_domains {
            for zone in &snapshot.zones {
                if domain == &zone.name || domain.ends_with(&format!(".{}", zone.name)) {
                    if !zone_names.contains(&zone.name) {
                        zone_names.push(zone.name.clone());
                    }
                    assigned_zones.insert(zone.id.clone());
                    resource_map
                        .entry(("zone".to_string(), zone.id.clone()))
                        .or_insert_with(|| (app_id.clone(), app_name.clone()));
                }
            }
        }

        apps.push(DiscoveredApp {
            id: app_id,
            account_id: snapshot.account.id.clone(),
            account_name: snapshot.account.name.clone(),
            name: app_name,
            kind: "worker_app".to_string(),
            workers: vec![worker.name.clone()],
            d1_databases: d1_names,
            r2_buckets: r2_names,
            kv_namespaces: kv_names,
            zones: zone_names,
            domains: worker.custom_domains.clone(),
        });
    }

    // Group Cloudflare Pages projects as logical apps
    for page in &snapshot.pages_projects {
        let app_id = format!("{}:pages:{}", snapshot.account.id, page.name);
        let app_name = page.name.clone();
        let mut zone_names = Vec::new();
        for domain in &page.custom_domains {
            for zone in &snapshot.zones {
                if domain == &zone.name || domain.ends_with(&format!(".{}", zone.name)) {
                    if !zone_names.contains(&zone.name) {
                        zone_names.push(zone.name.clone());
                    }
                    assigned_zones.insert(zone.id.clone());
                }
            }
        }
        resource_map.insert(
            ("pages".to_string(), page.name.clone()),
            (app_id.clone(), app_name.clone()),
        );
        let mut domains = page.custom_domains.clone();
        if !domains.contains(&page.subdomain) {
            domains.push(page.subdomain.clone());
        }
        apps.push(DiscoveredApp {
            id: app_id,
            account_id: snapshot.account.id.clone(),
            account_name: snapshot.account.name.clone(),
            name: app_name,
            kind: "pages_app".to_string(),
            workers: vec![],
            d1_databases: vec![],
            r2_buckets: vec![],
            kv_namespaces: vec![],
            zones: zone_names,
            domains,
        });
    }

    // Collect unassigned standalone resources
    let standalone_d1: Vec<String> = snapshot
        .d1_databases
        .iter()
        .filter(|d| !assigned_d1.contains(&d.uuid))
        .map(|d| d.name.clone())
        .collect();
    let standalone_r2: Vec<String> = snapshot
        .r2_buckets
        .iter()
        .filter(|r| !assigned_r2.contains(&r.name))
        .map(|r| r.name.clone())
        .collect();
    let standalone_kv: Vec<String> = snapshot
        .kv_namespaces
        .iter()
        .filter(|k| !assigned_kv.contains(&k.id))
        .map(|k| k.title.clone())
        .collect();
    let standalone_zones: Vec<String> = snapshot
        .zones
        .iter()
        .filter(|z| !assigned_zones.contains(&z.id))
        .map(|z| z.name.clone())
        .collect();

    if !standalone_d1.is_empty()
        || !standalone_r2.is_empty()
        || !standalone_kv.is_empty()
        || !standalone_zones.is_empty()
    {
        let standalone_id = format!("{}:standalone", snapshot.account.id);
        let standalone_name = "Standalone Resources".to_string();

        for d in &snapshot.d1_databases {
            if !assigned_d1.contains(&d.uuid) {
                resource_map.insert(
                    ("d1".to_string(), d.uuid.clone()),
                    (standalone_id.clone(), standalone_name.clone()),
                );
            }
        }
        for r in &snapshot.r2_buckets {
            if !assigned_r2.contains(&r.name) {
                resource_map.insert(
                    ("r2".to_string(), r.name.clone()),
                    (standalone_id.clone(), standalone_name.clone()),
                );
            }
        }
        for z in &snapshot.zones {
            if !assigned_zones.contains(&z.id) {
                resource_map.insert(
                    ("zone".to_string(), z.id.clone()),
                    (standalone_id.clone(), standalone_name.clone()),
                );
            }
        }

        apps.push(DiscoveredApp {
            id: standalone_id,
            account_id: snapshot.account.id.clone(),
            account_name: snapshot.account.name.clone(),
            name: standalone_name,
            kind: "standalone".to_string(),
            workers: vec![],
            d1_databases: standalone_d1,
            r2_buckets: standalone_r2,
            kv_namespaces: standalone_kv,
            zones: standalone_zones,
            domains: vec![],
        });
    }

    (apps, resource_map)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cloudflare::mock::demo_snapshots;

    #[test]
    fn groups_worker_with_bound_d1_r2_and_zone() {
        let snapshots = demo_snapshots();
        let (apps, map) = discover_apps(&snapshots[0]);

        let wt_app = apps
            .iter()
            .find(|a| a.name == "workout-tracker-api")
            .expect("workout-tracker-api app should exist");

        assert_eq!(wt_app.d1_databases, vec!["workout-tracker-prod"]);
        assert_eq!(wt_app.r2_buckets, vec!["wt-user-media"]);
        assert_eq!(wt_app.zones, vec!["workouttracker.dev"]);

        // Unbound backup bucket should be in Standalone Resources
        let standalone = apps
            .iter()
            .find(|a| a.kind == "standalone")
            .expect("standalone group should exist");
        assert_eq!(standalone.r2_buckets, vec!["db-nightly-backups"]);

        assert_eq!(
            map.get(&("d1".to_string(), "d1-wt-prod-001".to_string()))
                .map(|(_, name)| name.as_str()),
            Some("workout-tracker-api")
        );
    }
}
