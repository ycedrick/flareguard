use chrono::{Duration, Utc};

use super::types::{
    AccessAppInfo, AccountInfo, AccountPlanInfo, AccountSnapshot, AccountUsage24h, AiGatewayInfo,
    AiGatewayProviderStat, AuditLogEntry, CronTriggerInfo, D1Info, D1Metrics, D1UsageDetail,
    DailyUsagePoint, DnsRecordInfo, KvNamespaceInfo, PagesProjectInfo, QueueInfo, R2Info,
    R2UsageDetail, SslCertPackInfo, WorkerBinding, WorkerInfo, WorkerMetrics, WorkerUsageDetail,
    ZoneInfo, ZonePlanSummary,
};

fn build_7d_trend(base_reqs: u64, base_d1: u64, spike_day: usize) -> Vec<DailyUsagePoint> {
    let today = Utc::now().date_naive();
    (0..7)
        .rev()
        .enumerate()
        .map(|(idx, days_ago)| {
            let d = today - Duration::days(days_ago as i64);
            let mult = if idx == spike_day { 1.85 } else { 0.85 + (idx as f64 * 0.05) };
            DailyUsagePoint {
                date: d.format("%Y-%m-%d").to_string(),
                worker_requests: (base_reqs as f64 * mult) as u64,
                worker_errors: if idx == spike_day { 640 } else { 42 },
                d1_rows_read: (base_d1 as f64 * mult) as u64,
            }
        })
        .collect()
}

pub fn demo_snapshots() -> Vec<AccountSnapshot> {
    let soon_expiry = (Utc::now() + Duration::days(6)).to_rfc3339();
    let far_expiry = (Utc::now() + Duration::days(180)).to_rfc3339();

    vec![
        AccountSnapshot {
            token_id: "demo-token-personal".to_string(),
            token_label: "Demo — Personal Read-Only".to_string(),
            token_expires_at: Some(soon_expiry),
            account: AccountInfo {
                id: "acc_demo_personal_01".to_string(),
                name: "Personal Projects".to_string(),
            },
            plan: AccountPlanInfo {
                workers_plan: "free".to_string(),
                plan_source: "detected".to_string(),
                zone_plans: vec![
                    ZonePlanSummary {
                        zone_name: "workouttracker.dev".into(),
                        plan_name: "Free Website".into(),
                        monthly_price_usd: 0.0,
                    },
                    ZonePlanSummary {
                        zone_name: "oppi.app".into(),
                        plan_name: "Free Website".into(),
                        monthly_price_usd: 0.0,
                    },
                ],
            },
            workers: vec![
                WorkerInfo {
                    name: "workout-tracker-api".to_string(),
                    workers_dev_enabled: true, // Triggers CF-SEC-001
                    custom_domains: vec!["api.workouttracker.dev".to_string()],
                    bindings: vec![
                        WorkerBinding {
                            name: "DB".to_string(),
                            binding_type: "d1".to_string(),
                            resource_id: Some("d1-wt-prod-001".to_string()),
                            bucket_name: None,
                        },
                        WorkerBinding {
                            name: "UPLOADS".to_string(),
                            binding_type: "r2_bucket".to_string(),
                            resource_id: None,
                            bucket_name: Some("wt-user-media".to_string()),
                        },
                        WorkerBinding {
                            name: "RATE_CACHE".to_string(),
                            binding_type: "kv_namespace".to_string(),
                            resource_id: Some("kv-wt-cache-001".to_string()),
                            bucket_name: None,
                        },
                        WorkerBinding {
                            name: "BETTER_AUTH_SECRET".to_string(),
                            binding_type: "plain_text".to_string(), // Triggers CF-SEC-007
                            resource_id: None,
                            bucket_name: None,
                        },
                        WorkerBinding {
                            name: "STRIPE_WEBHOOK_SECRET".to_string(),
                            binding_type: "secret_text".to_string(), // Safe
                            resource_id: None,
                            bucket_name: None,
                        },
                    ],
                    metrics: Some(WorkerMetrics {
                        requests_1h: 12_400,
                        errors_1h: 410, // 3.3% -> Triggers CF-OPS-001
                        cpu_time_p99_ms: 28.4,
                    }),
                    cron_triggers: vec![CronTriggerInfo {
                        cron: "0 3 * * *".to_string(),
                        executions_24h: 24,
                        failures_24h: 5, // Triggers CF-OPS-003
                    }],
                },
                WorkerInfo {
                    name: "oppi-sync-worker".to_string(),
                    workers_dev_enabled: false,
                    custom_domains: vec!["sync.oppi.app".to_string()],
                    bindings: vec![WorkerBinding {
                        name: "SYNC_DB".to_string(),
                        binding_type: "d1".to_string(),
                        resource_id: Some("d1-oppi-sync-002".to_string()),
                        bucket_name: None,
                    }],
                    metrics: Some(WorkerMetrics {
                        requests_1h: 4_820,
                        errors_1h: 12,
                        cpu_time_p99_ms: 9.1,
                    }),
                    cron_triggers: vec![CronTriggerInfo {
                        cron: "*/15 * * * *".to_string(),
                        executions_24h: 96,
                        failures_24h: 0,
                    }],
                },
            ],
            d1_databases: vec![
                D1Info {
                    uuid: "d1-wt-prod-001".to_string(),
                    name: "workout-tracker-prod".to_string(),
                    file_size_bytes: 4_450_000_000, // 4.45 GB (>80% of 5GB free / triggers CF-OPS-002 on high read)
                    num_tables: 18,
                    metrics: Some(D1Metrics {
                        rows_read_1h: 6_420_000,
                        rows_written_1h: 45_000,
                    }),
                },
                D1Info {
                    uuid: "d1-oppi-sync-002".to_string(),
                    name: "oppi-sync-prod".to_string(),
                    file_size_bytes: 215_000_000,
                    num_tables: 9,
                    metrics: Some(D1Metrics {
                        rows_read_1h: 320_000,
                        rows_written_1h: 18_000,
                    }),
                },
            ],
            r2_buckets: vec![
                R2Info {
                    name: "wt-user-media".to_string(),
                    r2_dev_enabled: true, // Triggers CF-SEC-006
                    public_custom_domains: vec![],
                },
                R2Info {
                    name: "db-nightly-backups".to_string(),
                    r2_dev_enabled: false,
                    public_custom_domains: vec![],
                },
            ],
            kv_namespaces: vec![KvNamespaceInfo {
                id: "kv-wt-cache-001".to_string(),
                title: "wt-rate-cache".to_string(),
            }],
            pages_projects: vec![PagesProjectInfo {
                name: "workout-tracker-web".to_string(),
                subdomain: "workout-tracker-web.pages.dev".to_string(),
                custom_domains: vec!["workouttracker.dev".to_string()],
                latest_deployment_status: "failure".to_string(), // Triggers CF-OPS-005 & CF-SEC-013
                production_branch: "main".to_string(),
            }],
            access_apps: vec![AccessAppInfo {
                id: "acc_app_01".to_string(),
                name: "Staging Admin Portal".to_string(),
                domain: "admin.workouttracker.dev".to_string(),
                policies_count: 1,
                allows_everyone: true, // Triggers CF-SEC-014
            }],
            queues: vec![QueueInfo {
                id: "q_email_notif_01".to_string(),
                name: "email-notifications".to_string(),
                consumers_total: 1,
                backlog_messages: 1_850, // Triggers CF-OPS-004
                has_dlq: false,
            }],
            zones: vec![
                ZoneInfo {
                    id: "zone_wt_001".to_string(),
                    name: "workouttracker.dev".to_string(),
                    plan_name: "Free Website".to_string(),
                    plan_price_usd: 0.0,
                    ssl_mode: "flexible".to_string(),      // Triggers CF-SEC-002
                    always_use_https: false,               // Triggers CF-SEC-003
                    min_tls_version: "1.0".to_string(),    // Triggers CF-SEC-004
                    hsts_enabled: false,                   // Triggers CF-SEC-005
                    dnssec_status: "disabled".to_string(), // Triggers CF-SEC-008
                    waf_checked: true,
                    has_rate_limit_rule: false, // Triggers CF-SEC-011
                    has_waf_rule: false,
                    dns_records: vec![
                        DnsRecordInfo {
                            id: "dns_01".to_string(),
                            record_type: "A".to_string(),
                            name: "legacy.workouttracker.dev".to_string(),
                            content: "203.0.113.42".to_string(),
                            proxied: false, // Triggers CF-SEC-009
                            dangling_status: None,
                        },
                        DnsRecordInfo {
                            id: "dns_02".to_string(),
                            record_type: "CNAME".to_string(),
                            name: "api.workouttracker.dev".to_string(),
                            content: "workout-tracker-api.workers.dev".to_string(),
                            proxied: true,
                            dangling_status: None,
                        },
                        DnsRecordInfo {
                            id: "dns_03".to_string(),
                            record_type: "CNAME".to_string(),
                            name: "docs.workouttracker.dev".to_string(),
                            content: "old-workout-docs.github.io".to_string(),
                            proxied: false,
                            dangling_status: Some("nxdomain".to_string()), // Triggers CF-SEC-012
                        },
                    ],
                },
                ZoneInfo {
                    id: "zone_oppi_002".to_string(),
                    name: "oppi.app".to_string(),
                    plan_name: "Free Website".to_string(),
                    plan_price_usd: 0.0,
                    ssl_mode: "strict".to_string(),
                    always_use_https: true,
                    min_tls_version: "1.2".to_string(),
                    hsts_enabled: true,
                    dnssec_status: "active".to_string(),
                    waf_checked: true,
                    has_rate_limit_rule: true,
                    has_waf_rule: true,
                    dns_records: vec![],
                },
            ],
            ai_gateways: vec![AiGatewayInfo {
                id: "workout-coach-gw".to_string(),
                account_id: "acc_demo_personal_01".to_string(),
                account_name: "Personal Projects".to_string(),
                name: "workout-coach-gw".to_string(),
                authentication: false, // Triggers CF-AI-001
                cache_invalidate_on_update: false,
                cache_ttl: 0, // Triggers CF-AI-003
                collect_logs: true,
                rate_limiting_interval: None,
                rate_limiting_limit: None, // Triggers CF-AI-002
                rate_limiting_technique: None,
                requests_24h: 14_820,
                cached_requests_24h: 0,
                errors_24h: 920,
                tokens_24h: 6_420_000,
                estimated_cost_usd: 18.42,
                estimated_savings_usd: 0.0,
                avg_latency_ms: 842.5,
                top_providers: vec![
                    AiGatewayProviderStat {
                        provider: "openai".into(),
                        requests: 8_410,
                        cost_usd: 11.80,
                    },
                    AiGatewayProviderStat {
                        provider: "google-ai-studio".into(),
                        requests: 4_290,
                        cost_usd: 4.12,
                    },
                    AiGatewayProviderStat {
                        provider: "workers-ai".into(),
                        requests: 2_120,
                        cost_usd: 2.50,
                    },
                ],
            }],
            ssl_certs: vec![SslCertPackInfo {
                id: "cert_demo_wt_01".to_string(),
                zone_id: "zone_wt_001".to_string(),
                zone_name: "workouttracker.dev".to_string(),
                status: "active".to_string(),
                hosts: vec![
                    "workouttracker.dev".into(),
                    "*.workouttracker.dev".into(),
                ],
                expires_on: Some((Utc::now() + Duration::days(9)).to_rfc3339()), // Triggers CF-SEC-015
            }],
            audit_logs: vec![
                AuditLogEntry {
                    id: "aud_demo_01".to_string(),
                    action_type: "dns_record.update".to_string(),
                    actor_email: "admin@workouttracker.dev".to_string(),
                    actor_ip: Some("198.51.100.14".to_string()),
                    interface: Some("UI".to_string()),
                    action_result: "success".to_string(),
                    resource_type: "dns_record".to_string(),
                    resource_name: Some("legacy.workouttracker.dev".to_string()),
                    summary: "Updated A record legacy.workouttracker.dev (proxied=false)".to_string(),
                    old_value: Some(r#"{ "proxied": true, "content": "203.0.113.42" }"#.to_string()),
                    new_value: Some(r#"{ "proxied": false, "content": "203.0.113.42" }"#.to_string()),
                    is_sensitive: true,
                    occurred_at: (Utc::now() - Duration::hours(3)).to_rfc3339(),
                },
                AuditLogEntry {
                    id: "aud_demo_02".to_string(),
                    action_type: "worker.secret.put".to_string(),
                    actor_email: "ci-bot@workouttracker.dev".to_string(),
                    actor_ip: Some("140.82.112.9".to_string()),
                    interface: Some("Wrangler".to_string()),
                    action_result: "success".to_string(),
                    resource_type: "worker".to_string(),
                    resource_name: Some("workout-tracker-api".to_string()),
                    summary: "Rotated secret STRIPE_WEBHOOK_SECRET on workout-tracker-api".to_string(),
                    old_value: Some(r#"{ "secret": "STRIPE_WEBHOOK_SECRET (v2)" }"#.to_string()),
                    new_value: Some(r#"{ "secret": "STRIPE_WEBHOOK_SECRET (v3)" }"#.to_string()),
                    is_sensitive: true,
                    occurred_at: (Utc::now() - Duration::hours(9)).to_rfc3339(),
                },
                AuditLogEntry {
                    id: "aud_demo_03".to_string(),
                    action_type: "zone.ssl.change".to_string(),
                    actor_email: "admin@workouttracker.dev".to_string(),
                    actor_ip: Some("198.51.100.14".to_string()),
                    interface: Some("API".to_string()),
                    action_result: "success".to_string(),
                    resource_type: "zone".to_string(),
                    resource_name: Some("workouttracker.dev".to_string()),
                    summary: "Changed SSL mode on workouttracker.dev to flexible".to_string(),
                    old_value: Some(r#"{ "ssl": "strict" }"#.to_string()),
                    new_value: Some(r#"{ "ssl": "flexible" }"#.to_string()),
                    is_sensitive: true,
                    occurred_at: (Utc::now() - Duration::days(2)).to_rfc3339(),
                },
            ],
            usage_24h: AccountUsage24h {
                worker_requests_24h: 92_400, // 92.4% of 100K/day Workers Free cap!
                worker_cpu_ms_24h: 1_240_000.0,
                d1_rows_read_24h: 4_650_000,   // 93% of 5M/day D1 Free cap!
                d1_rows_written_24h: 88_200,   // 88.2% of 100K/day Free cap!
                d1_storage_bytes: 4_665_000_000,
                r2_storage_bytes: 3_400_000_000,
                r2_class_a_24h: 14_200,
                r2_class_b_24h: 185_000,
                daily_trend: build_7d_trend(74_000, 3_600_000, 5),
                worker_breakdown: vec![
                    WorkerUsageDetail {
                        script_name: "workout-tracker-api".into(),
                        requests_24h: 72_100,
                        requests_7d: 448_000,
                        errors_24h: 1_420,
                        cpu_time_ms_24h: 980_000.0,
                        cpu_p99_ms: 28.4,
                    },
                    WorkerUsageDetail {
                        script_name: "oppi-sync-worker".into(),
                        requests_24h: 20_300,
                        requests_7d: 138_000,
                        errors_24h: 24,
                        cpu_time_ms_24h: 260_000.0,
                        cpu_p99_ms: 9.1,
                    },
                ],
                d1_breakdown: vec![
                    D1UsageDetail {
                        database_id: "d1-wt-prod-001".into(),
                        database_name: "workout-tracker-prod".into(),
                        rows_read_24h: 4_280_000,
                        rows_read_7d: 26_400_000,
                        rows_written_24h: 72_000,
                        queries_24h: 1_000,
                        avg_rows_per_query: 4_280.0, // Triggers missing-index insight!
                        storage_bytes: 4_450_000_000,
                    },
                    D1UsageDetail {
                        database_id: "d1-oppi-sync-002".into(),
                        database_name: "oppi-sync-prod".into(),
                        rows_read_24h: 370_000,
                        rows_read_7d: 2_310_000,
                        rows_written_24h: 16_200,
                        queries_24h: 8_400,
                        avg_rows_per_query: 44.0,
                        storage_bytes: 215_000_000,
                    },
                ],
                r2_breakdown: vec![
                    R2UsageDetail {
                        bucket_name: "wt-user-media".into(),
                        storage_bytes: 2_600_000_000,
                        object_count: 14_820,
                        class_a_ops_24h: 11_400,
                        class_b_ops_24h: 182_000,
                    },
                    R2UsageDetail {
                        bucket_name: "db-nightly-backups".into(),
                        storage_bytes: 800_000_000,
                        object_count: 42,
                        class_a_ops_24h: 2_800,
                        class_b_ops_24h: 3_000,
                    },
                ],
            },
        },
        AccountSnapshot {
            token_id: "demo-token-acme".to_string(),
            token_label: "Demo — Acme Client Prod".to_string(),
            token_expires_at: Some(far_expiry),
            account: AccountInfo {
                id: "acc_demo_acme_02".to_string(),
                name: "Acme Client Production".to_string(),
            },
            plan: AccountPlanInfo {
                workers_plan: "paid".to_string(),
                plan_source: "detected".to_string(),
                zone_plans: vec![ZonePlanSummary {
                    zone_name: "acme-store.io".into(),
                    plan_name: "Pro Website".into(),
                    monthly_price_usd: 20.0,
                }],
            },
            workers: vec![WorkerInfo {
                name: "acme-checkout-edge".to_string(),
                workers_dev_enabled: false,
                custom_domains: vec!["checkout.acme-store.io".to_string()],
                bindings: vec![
                    WorkerBinding {
                        name: "ORDERS_DB".to_string(),
                        binding_type: "d1".to_string(),
                        resource_id: Some("d1-acme-orders-003".to_string()),
                        bucket_name: None,
                    },
                    WorkerBinding {
                        name: "INVOICES_BUCKET".to_string(),
                        binding_type: "r2_bucket".to_string(),
                        resource_id: None,
                        bucket_name: Some("acme-invoices-private".to_string()),
                    },
                ],
                metrics: Some(WorkerMetrics {
                    requests_1h: 48_900,
                    errors_1h: 35,
                    cpu_time_p99_ms: 14.2,
                }),
                cron_triggers: vec![],
            }],
            d1_databases: vec![D1Info {
                uuid: "d1-acme-orders-003".to_string(),
                name: "acme-orders-prod".to_string(),
                file_size_bytes: 1_200_000_000,
                num_tables: 24,
                metrics: Some(D1Metrics {
                    rows_read_1h: 890_000,
                    rows_written_1h: 22_000,
                }),
            }],
            r2_buckets: vec![R2Info {
                name: "acme-invoices-private".to_string(),
                r2_dev_enabled: false,
                public_custom_domains: vec!["files.acme-store.io".to_string()], // Triggers CF-SEC-006
            }],
            kv_namespaces: vec![],
            pages_projects: vec![],
            access_apps: vec![],
            queues: vec![QueueInfo {
                id: "q_acme_orders".to_string(),
                name: "acme-order-fulfillment".to_string(),
                consumers_total: 1,
                backlog_messages: 12,
                has_dlq: true,
            }],
            zones: vec![ZoneInfo {
                id: "zone_acme_003".to_string(),
                name: "acme-store.io".to_string(),
                plan_name: "Pro Website".to_string(),
                plan_price_usd: 20.0,
                ssl_mode: "strict".to_string(),
                always_use_https: true,
                min_tls_version: "1.2".to_string(),
                hsts_enabled: true,
                dnssec_status: "disabled".to_string(), // Triggers CF-SEC-008
                waf_checked: true,
                has_rate_limit_rule: true,
                has_waf_rule: true,
                dns_records: vec![],
            }],
            ai_gateways: vec![AiGatewayInfo {
                id: "acme-support-gw".to_string(),
                account_id: "acc_demo_acme_02".to_string(),
                account_name: "Acme Client Production".to_string(),
                name: "acme-support-gw".to_string(),
                authentication: true,
                cache_invalidate_on_update: true,
                cache_ttl: 3600,
                collect_logs: true,
                rate_limiting_interval: Some(60),
                rate_limiting_limit: Some(120),
                rate_limiting_technique: Some("sliding".into()),
                requests_24h: 32_400,
                cached_requests_24h: 13_932,
                errors_24h: 48,
                tokens_24h: 12_100_000,
                estimated_cost_usd: 24.15,
                estimated_savings_usd: 18.20,
                avg_latency_ms: 412.0,
                top_providers: vec![
                    AiGatewayProviderStat {
                        provider: "anthropic".into(),
                        requests: 19_200,
                        cost_usd: 17.65,
                    },
                    AiGatewayProviderStat {
                        provider: "openai".into(),
                        requests: 9_800,
                        cost_usd: 5.90,
                    },
                    AiGatewayProviderStat {
                        provider: "workers-ai".into(),
                        requests: 3_400,
                        cost_usd: 0.60,
                    },
                ],
            }],
            ssl_certs: vec![SslCertPackInfo {
                id: "cert_demo_acme_01".to_string(),
                zone_id: "zone_acme_003".to_string(),
                zone_name: "acme-store.io".to_string(),
                status: "active".to_string(),
                hosts: vec!["acme-store.io".into(), "*.acme-store.io".into()],
                expires_on: Some((Utc::now() + Duration::days(74)).to_rfc3339()),
            }],
            audit_logs: vec![AuditLogEntry {
                id: "aud_acme_01".to_string(),
                action_type: "worker.deploy".to_string(),
                actor_email: "release@acme-store.io".to_string(),
                actor_ip: Some("203.0.113.88".to_string()),
                interface: Some("Wrangler".to_string()),
                action_result: "success".to_string(),
                resource_type: "worker".to_string(),
                resource_name: Some("acme-checkout-edge".to_string()),
                summary: "Deployed version 4.12.0 of acme-checkout-edge".to_string(),
                old_value: Some(r#"{ "version": "4.11.9" }"#.to_string()),
                new_value: Some(r#"{ "version": "4.12.0" }"#.to_string()),
                is_sensitive: false,
                occurred_at: (Utc::now() - Duration::hours(5)).to_rfc3339(),
            }],
            usage_24h: AccountUsage24h {
                worker_requests_24h: 460_000, // 13.8M / 30d
                worker_cpu_ms_24h: 2_100_000.0,
                d1_rows_read_24h: 22_000_000,
                d1_rows_written_24h: 450_000,
                d1_storage_bytes: 1_200_000_000,
                r2_storage_bytes: 14_500_000_000, // 14.5 GB
                r2_class_a_24h: 42_000,
                r2_class_b_24h: 380_000,
                daily_trend: build_7d_trend(410_000, 19_500_000, 3),
                worker_breakdown: vec![WorkerUsageDetail {
                    script_name: "acme-checkout-edge".into(),
                    requests_24h: 460_000,
                    requests_7d: 2_980_000,
                    errors_24h: 180,
                    cpu_time_ms_24h: 2_100_000.0,
                    cpu_p99_ms: 14.2,
                }],
                d1_breakdown: vec![D1UsageDetail {
                    database_id: "d1-acme-orders-003".into(),
                    database_name: "acme-orders-prod".into(),
                    rows_read_24h: 22_000_000,
                    rows_read_7d: 145_000_000,
                    rows_written_24h: 450_000,
                    queries_24h: 120_000,
                    avg_rows_per_query: 183.3,
                    storage_bytes: 1_200_000_000,
                }],
                r2_breakdown: vec![R2UsageDetail {
                    bucket_name: "acme-invoices-private".into(),
                    storage_bytes: 14_500_000_000,
                    object_count: 89_400,
                    class_a_ops_24h: 42_000,
                    class_b_ops_24h: 380_000,
                }],
            },
        },
    ]
}
