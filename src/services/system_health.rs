use laravel::cache;
use laravel::db;
use laravel::prelude::*;
use serde::Serialize;

use crate::actions::billing;
use crate::models::{
    AuditLog, CompanySetting, Invoice, InvoiceStatus, MikrotikRouter, PaymentWebhookLog,
    Subscription, SubscriptionStatus, SystemBackup, Ticket,
};

pub const SCHEDULER_HEARTBEAT_KEY: &str = "iqbill:heartbeat:scheduler";
pub const WORKER_HEARTBEAT_KEY: &str = "iqbill:heartbeat:worker";

#[derive(Debug, Clone, Serialize)]
pub struct HeartbeatInfo {
    pub status: String,
    pub last_seen_at: Option<String>,
    pub age_seconds: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AuditLogRow {
    pub id: i64,
    pub action: String,
    pub auditable_type: String,
    pub auditable_id: i64,
    pub ip_address: Option<String>,
    pub created_at: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct HostMetrics {
    pub os: String,
    pub arch: String,
    pub cpu_cores: usize,
    pub app_version: String,
    pub storage_bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ServiceCheck {
    pub name: String,
    pub status: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SystemHealthSnapshot {
    pub status: String,
    pub checked_at: String,
    pub database_ok: bool,
    pub cache_ok: bool,
    pub host: HostMetrics,
    pub services: Vec<ServiceCheck>,
    pub scheduler: HeartbeatInfo,
    pub queue_worker: HeartbeatInfo,
    pub queue_pending_jobs: u64,
    pub queue_failed_jobs: u64,
    pub routers_total: u64,
    pub routers_reachable: u64,
    pub pending_mikrotik_syncs: u64,
    pub active_subscriptions: u64,
    pub isolated_subscriptions: u64,
    pub unpaid_invoices: u64,
    pub overdue_invoices: u64,
    pub open_tickets: u64,
    pub failed_webhooks_24h: u64,
    pub system_backups_count: u64,
    pub recent_audits: Vec<AuditLogRow>,
}

pub async fn record_scheduler_heartbeat() -> laravel::Result<()> {
    let ts = laravel::now().timestamp().as_second();
    cache::put(SCHEDULER_HEARTBEAT_KEY, ts, 24.hours()).await
}

pub async fn record_worker_heartbeat() -> laravel::Result<()> {
    let ts = laravel::now().timestamp().as_second();
    cache::put(WORKER_HEARTBEAT_KEY, ts, 24.hours()).await
}

async fn read_heartbeat(key: &str, stale_after_secs: i64) -> HeartbeatInfo {
    let stored: Option<i64> = cache::get(key).await.ok().flatten();
    let now_secs = laravel::now().timestamp().as_second();

    match stored {
        Some(ts) => {
            let age = (now_secs - ts).max(0);
            let status = if age <= stale_after_secs {
                "healthy"
            } else {
                "stale"
            };
            let formatted = laravel::time::Timestamp::from_second(ts)
                .map(|t| t.to_string())
                .ok();
            HeartbeatInfo {
                status: status.to_string(),
                last_seen_at: formatted,
                age_seconds: Some(age),
            }
        }
        None => HeartbeatInfo {
            status: "never".to_string(),
            last_seen_at: None,
            age_seconds: None,
        },
    }
}

pub async fn health_snapshot() -> laravel::Result<SystemHealthSnapshot> {
    let database_ok = db::table("users").exists().await.is_ok();
    let cache_ok = cache::put("iqbill:health:probe", 1i32, 2.minutes())
        .await
        .is_ok();
    let scheduler = read_heartbeat(SCHEDULER_HEARTBEAT_KEY, 180).await;
    let queue_worker = read_heartbeat(WORKER_HEARTBEAT_KEY, 600).await;

    let queue_pending_jobs = db::table("jobs").count().await.unwrap_or(0);
    let queue_failed_jobs = db::table("failed_jobs").count().await.unwrap_or(0);

    let routers_total = MikrotikRouter::query()
        .filter(MikrotikRouter::is_active.eq(true))
        .count()
        .await
        .unwrap_or(0);
    let routers_reachable = MikrotikRouter::query()
        .filter(MikrotikRouter::is_active.eq(true) & MikrotikRouter::is_reachable.eq(true))
        .count()
        .await
        .unwrap_or(0);

    let pending_mikrotik_syncs = Subscription::query()
        .filter(
            Subscription::mikrotik_sync_status.eq("pending")
                | Subscription::mikrotik_sync_status.eq("failed"),
        )
        .count()
        .await
        .unwrap_or(0);

    let active_subscriptions = Subscription::query()
        .filter(Subscription::status.eq(SubscriptionStatus::Active))
        .count()
        .await
        .unwrap_or(0);
    let isolated_subscriptions = Subscription::query()
        .filter(Subscription::status.eq(SubscriptionStatus::Isolated))
        .count()
        .await
        .unwrap_or(0);

    let today = billing::today_jakarta();
    let unpaid_invoices = Invoice::query()
        .filter(Invoice::status.eq(InvoiceStatus::Unpaid))
        .count()
        .await
        .unwrap_or(0);
    let overdue_invoices = Invoice::query()
        .filter(Invoice::status.eq(InvoiceStatus::Unpaid) & Invoice::due_date.lt(today))
        .count()
        .await
        .unwrap_or(0);

    let open_tickets = Ticket::query()
        .filter(Ticket::status.eq("open") | Ticket::status.eq("in_progress"))
        .count()
        .await
        .unwrap_or(0);

    let since_24h = laravel::now().timestamp() - 24.hours();
    let failed_webhooks_24h = PaymentWebhookLog::query()
        .filter(
            (PaymentWebhookLog::processing_status.eq("failed")
                | PaymentWebhookLog::processing_status.eq("rejected_invalid_auth"))
                & PaymentWebhookLog::created_at.ge(since_24h),
        )
        .count()
        .await
        .unwrap_or(0);

    let system_backups_count = SystemBackup::query().count().await.unwrap_or(0);

    let recent_audits = AuditLog::query()
        .order_by(AuditLog::id.desc())
        .limit(15)
        .get()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|a| AuditLogRow {
            id: a.id,
            action: a.action,
            auditable_type: a.auditable_type,
            auditable_id: a.auditable_id,
            ip_address: a.ip_address,
            created_at: a.created_at.map(|t| t.to_string()),
        })
        .collect();

    let settings = CompanySetting::current().await.ok();
    let storage_bytes = compute_dir_size("storage/app");
    let host = HostMetrics {
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        cpu_cores: std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1),
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        storage_bytes,
    };

    let sumopod_configured = settings
        .as_ref()
        .is_some_and(|s| s.sumopod_api_key_encrypted.is_some());
    let gowa_configured = settings
        .as_ref()
        .is_some_and(|s| s.wa_gateway_url.as_deref().is_some_and(|u| !u.trim().is_empty()));
    let tg_configured = settings
        .as_ref()
        .is_some_and(|s| s.telegram_enabled && s.telegram_bot_token_encrypted.is_some());

    let services = vec![
        ServiceCheck {
            name: "Database".to_string(),
            status: if database_ok { "ok" } else { "failed" }.to_string(),
            detail: if database_ok {
                "Primary database reachable".to_string()
            } else {
                "Connection error".to_string()
            },
        },
        ServiceCheck {
            name: "Cache Store".to_string(),
            status: if cache_ok { "ok" } else { "failed" }.to_string(),
            detail: if cache_ok {
                "Cache read/write healthy".to_string()
            } else {
                "Cache write failed".to_string()
            },
        },
        ServiceCheck {
            name: "MikroTik Fleet".to_string(),
            status: if routers_total == 0 {
                "pending"
            } else if routers_reachable == routers_total {
                "ok"
            } else {
                "stale"
            }
            .to_string(),
            detail: format!("{routers_reachable}/{routers_total} active routers reachable"),
        },
        ServiceCheck {
            name: "Sumopod QRIS".to_string(),
            status: if sumopod_configured { "ok" } else { "pending" }.to_string(),
            detail: if sumopod_configured {
                format!(
                    "Mode: {}",
                    settings
                        .as_ref()
                        .map(|s| s.sumopod_environment.to_uppercase())
                        .unwrap_or_else(|| "SANDBOX".to_string())
                )
            } else {
                "API key not configured".to_string()
            },
        },
        ServiceCheck {
            name: "Go-WhatsApp".to_string(),
            status: if gowa_configured { "ok" } else { "pending" }.to_string(),
            detail: settings
                .as_ref()
                .and_then(|s| s.wa_gateway_url.clone())
                .unwrap_or_else(|| "Gateway URL not set".to_string()),
        },
        ServiceCheck {
            name: "Telegram Bot".to_string(),
            status: if tg_configured { "ok" } else { "pending" }.to_string(),
            detail: if tg_configured {
                "Enabled & token configured".to_string()
            } else {
                "Disabled or not configured".to_string()
            },
        },
    ];

    let status = if !database_ok || !cache_ok || queue_failed_jobs > 0 {
        "degraded"
    } else {
        "healthy"
    };

    Ok(SystemHealthSnapshot {
        status: status.to_string(),
        checked_at: laravel::now().to_string(),
        database_ok,
        cache_ok,
        host,
        services,
        scheduler,
        queue_worker,
        queue_pending_jobs,
        queue_failed_jobs,
        routers_total,
        routers_reachable,
        pending_mikrotik_syncs,
        active_subscriptions,
        isolated_subscriptions,
        unpaid_invoices,
        overdue_invoices,
        open_tickets,
        failed_webhooks_24h,
        system_backups_count,
        recent_audits,
    })
}

fn compute_dir_size(path: &str) -> u64 {
    let mut total = 0u64;
    let Ok(entries) = std::fs::read_dir(path) else {
        return 0;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            if let Some(s) = p.to_str() {
                total = total.saturating_add(compute_dir_size(s));
            }
        } else if let Ok(meta) = entry.metadata() {
            total = total.saturating_add(meta.len());
        }
    }
    total
}
