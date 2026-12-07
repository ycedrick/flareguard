use chrono::Utc;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;

use crate::cloudflare::types::DnsRecordInfo;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DnsDiffLine {
    pub change_type: String, // "added" | "removed" | "modified"
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DnsSnapshotSummary {
    pub zone_id: String,
    pub zone_name: String,
    pub account_id: String,
    pub account_name: String,
    pub record_count: usize,
    pub snapshot_count: i64,
    pub last_changed_at: String,
    pub recent_diff: Vec<DnsDiffLine>,
}

pub fn hash_dns_records(records: &[DnsRecordInfo]) -> String {
    let mut keys: Vec<String> = records
        .iter()
        .map(|r| format!("{}|{}|{}|{}", r.record_type, r.name, r.content, r.proxied))
        .collect();
    keys.sort();
    let mut hasher = Sha256::new();
    hasher.update(keys.join("\n"));
    hex::encode(hasher.finalize())
}

pub fn compute_dns_diff(prev: &[DnsRecordInfo], curr: &[DnsRecordInfo]) -> Vec<DnsDiffLine> {
    let prev_map: HashMap<&str, &DnsRecordInfo> =
        prev.iter().map(|r| (r.id.as_str(), r)).collect();
    let curr_map: HashMap<&str, &DnsRecordInfo> =
        curr.iter().map(|r| (r.id.as_str(), r)).collect();

    let mut diffs = Vec::new();
    for (id, c) in &curr_map {
        match prev_map.get(id) {
            None => diffs.push(DnsDiffLine {
                change_type: "added".into(),
                summary: format!("+ {} {} → {}", c.record_type, c.name, c.content),
            }),
            Some(p) => {
                if p.content != c.content || p.proxied != c.proxied || p.name != c.name {
                    diffs.push(DnsDiffLine {
                        change_type: "modified".into(),
                        summary: format!(
                            "~ {} {}: {} (proxied={}) → {} (proxied={})",
                            c.record_type, c.name, p.content, p.proxied, c.content, c.proxied
                        ),
                    });
                }
            }
        }
    }
    for (id, p) in &prev_map {
        if !curr_map.contains_key(id) {
            diffs.push(DnsDiffLine {
                change_type: "removed".into(),
                summary: format!("- {} {} → {}", p.record_type, p.name, p.content),
            });
        }
    }
    diffs
}

pub fn export_bind_zone_file(zone_name: &str, records: &[DnsRecordInfo]) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        ";; FlareGuard DNS Backup for {zone_name}\n;; Exported: {}\n\n",
        Utc::now().to_rfc3339()
    ));
    out.push_str(&format!("$ORIGIN {zone_name}.\n$TTL 300\n\n"));

    for r in records {
        let fqdn = if r.name.ends_with('.') {
            r.name.clone()
        } else {
            format!("{}.", r.name)
        };
        let value = if r.record_type == "TXT" && !r.content.starts_with('"') {
            format!("\"{}\"", r.content)
        } else {
            r.content.clone()
        };
        out.push_str(&format!(
            "{:<40} 300 IN {:<6} {} ; proxied={}\n",
            fqdn, r.record_type, value, r.proxied
        ));
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(id: &str, rtype: &str, name: &str, content: &str, proxied: bool) -> DnsRecordInfo {
        DnsRecordInfo {
            id: id.into(),
            record_type: rtype.into(),
            name: name.into(),
            content: content.into(),
            proxied,
            dangling_status: None,
        }
    }

    #[test]
    fn computes_dns_diffs_and_exports_bind_zone_file() {
        let prev = vec![
            rec("1", "A", "api.example.com", "1.1.1.1", true),
            rec("2", "CNAME", "old.example.com", "old.github.io", false),
        ];
        let curr = vec![
            rec("1", "A", "api.example.com", "2.2.2.2", false),
            rec("3", "TXT", "example.com", "v=spf1 ~all", false),
        ];

        let diffs = compute_dns_diff(&prev, &curr);
        assert_eq!(diffs.len(), 3);
        assert!(diffs.iter().any(|d| d.change_type == "added"));
        assert!(diffs.iter().any(|d| d.change_type == "modified"));
        assert!(diffs.iter().any(|d| d.change_type == "removed"));

        let bind = export_bind_zone_file("example.com", &curr);
        assert!(bind.contains("$ORIGIN example.com."));
        assert!(bind.contains("api.example.com."));
        assert!(bind.contains("\"v=spf1 ~all\""));
    }
}
