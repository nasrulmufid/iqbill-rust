use std::collections::HashMap;

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::actions::billing;
use crate::models::{CompanySetting, Customer, MikrotikRouter, PppoeUsageLog, Subscription};
use crate::services::mikrotik;

#[laravel::query]
pub struct UsageQuery {
    pub date: Option<String>,
}

#[derive(Serialize)]
struct UsageRow {
    subscription_id: i64,
    service_username: String,
    customer_name: String,
    router_name: String,
    address: Option<String>,
    rx_bytes: i64,
    tx_bytes: i64,
    total_bytes: i64,
    uptime_seconds: i64,
    recorded_date: String,
    last_recorded_at: String,
}

pub async fn index(Query(q): Query<UsageQuery>) -> laravel::Result<Page> {
    let settings = CompanySetting::current().await?;
    let selected_date = q
        .date
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| billing::today_jakarta().to_string());

    let subs: HashMap<i64, Subscription> = Subscription::all()
        .await?
        .into_iter()
        .map(|s| (s.id, s))
        .collect();
    let customers: HashMap<i64, Customer> = Customer::all()
        .await?
        .into_iter()
        .map(|c| (c.id, c))
        .collect();
    let routers: HashMap<i64, MikrotikRouter> = MikrotikRouter::all()
        .await?
        .into_iter()
        .map(|r| (r.id, r))
        .collect();

    let raw_logs = PppoeUsageLog::query()
        .order_by(PppoeUsageLog::id.desc())
        .get()
        .await?;

    let mut agg: HashMap<(i64, i64), UsageRow> = HashMap::new();
    for l in raw_logs {
        let d_str = l.recorded_date.to_string();
        if d_str != selected_date {
            continue;
        }
        let key = (l.subscription_id, l.mikrotik_router_id);
        let sub = subs.get(&l.subscription_id);
        let entry = agg.entry(key).or_insert_with(|| UsageRow {
            subscription_id: l.subscription_id,
            service_username: sub
                .map(|s| s.service_username.clone())
                .unwrap_or_else(|| "-".to_string()),
            customer_name: sub
                .and_then(|s| customers.get(&s.customer_id))
                .map(|c| c.full_name.clone())
                .unwrap_or_else(|| "-".to_string()),
            router_name: routers
                .get(&l.mikrotik_router_id)
                .map(|r| r.name.clone())
                .unwrap_or_else(|| "-".to_string()),
            address: l.address.clone(),
            rx_bytes: 0,
            tx_bytes: 0,
            total_bytes: 0,
            uptime_seconds: 0,
            recorded_date: d_str.clone(),
            last_recorded_at: l.recorded_at.to_string(),
        });
        entry.rx_bytes += l.rx_bytes_delta.max(0);
        entry.tx_bytes += l.tx_bytes_delta.max(0);
        entry.total_bytes = entry.rx_bytes + entry.tx_bytes;
        if l.uptime_seconds > entry.uptime_seconds {
            entry.uptime_seconds = l.uptime_seconds;
        }
    }

    let mut logs: Vec<UsageRow> = agg.into_values().collect();
    logs.sort_by_key(|a| std::cmp::Reverse(a.total_bytes));

    Ok(inertia::render(
        "Admin/Mikrotik/Usage",
        props! {
            logs,
            selected_date,
            usage_tracking_enabled => settings.usage_tracking_enabled,
        },
    ))
}

pub async fn sync() -> laravel::Result<Redirect> {
    let (synced, errors) = mikrotik::sync_pppoe_usage().await?;
    inertia::flash(
        "toast",
        format!(
            "PPPoE usage sync finished: {synced} session(s) recorded ({errors} router error(s))."
        ),
    )?;
    Ok(redirect!(index))
}
