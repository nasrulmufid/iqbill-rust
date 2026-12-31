use std::collections::HashMap;

use laravel::auth::Authenticated;
use laravel::numeric::Decimal;
use laravel::prelude::*;
use serde::Serialize;

use crate::actions::billing;
use crate::models::{
    Customer, Invoice, InvoiceStatus, MikrotikRouter, Package, Payment, PaymentStatus, Subscription,
    SubscriptionStatus, Ticket, User, UserRole,
};
use crate::services::system_health;

#[derive(Serialize)]
struct MonthlyRevenuePoint {
    key: String,
    label: String,
    gross: f64,
    fee: f64,
    net: f64,
    tx_count: usize,
}

#[derive(Serialize)]
struct RecentInvoiceRow {
    id: i64,
    invoice_number: String,
    customer_id: i64,
    customer_name: String,
    customer_code: String,
    total_amount: String,
    status: InvoiceStatus,
    due_date: String,
    smart_payment_url: String,
}

fn dec_to_f64(d: &Decimal) -> f64 {
    d.to_string().parse::<f64>().unwrap_or(0.0)
}

fn last_6_months_jakarta() -> Vec<(String, String)> {
    let today = billing::today_jakarta();
    let mut year = today.year();
    let mut month = today.month() as i32;
    let names = [
        "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
    ];
    let mut out = Vec::with_capacity(6);
    for _ in 0..6 {
        let key = format!("{year:04}-{month:02}");
        let label = names[(month - 1) as usize].to_string();
        out.push((key, label));
        month -= 1;
        if month == 0 {
            month = 12;
            year -= 1;
        }
    }
    out.reverse();
    out
}

pub async fn show(Authenticated(actor): Authenticated<User>) -> laravel::Result<Response> {
    let customers = Customer::all().await?;
    let total_customers = customers.len() as u64;
    let customer_map: HashMap<i64, (String, String)> = customers
        .iter()
        .map(|c| (c.id, (c.full_name.clone(), c.customer_code.clone())))
        .collect();

    let subs = Subscription::all().await?;
    let mut active_subscriptions = 0u64;
    let mut isolated_subscriptions = 0u64;
    let mut pending_installation = 0u64;
    let mut pending_sync_count = 0u64;
    for s in &subs {
        match s.status {
            SubscriptionStatus::Active => active_subscriptions += 1,
            SubscriptionStatus::Isolated => isolated_subscriptions += 1,
            SubscriptionStatus::PendingInstallation => pending_installation += 1,
            _ => {}
        }
        if s.mikrotik_sync_status == "pending" || s.mikrotik_sync_status == "failed" {
            pending_sync_count += 1;
        }
    }

    let routers = MikrotikRouter::all().await?;
    let active_routers = routers.iter().filter(|r| r.is_active).count() as u64;
    let online_routers = routers.iter().filter(|r| r.is_active && r.is_reachable).count() as u64;
    let offline_routers = active_routers.saturating_sub(online_routers);

    let active_packages = Package::query().filter(Package::is_active.eq(true)).count().await?;

    let open_tickets = Ticket::query()
        .filter(Ticket::status.eq("open") | Ticket::status.eq("in_progress") | Ticket::status.eq("waiting_customer"))
        .count()
        .await?;

    let all_invoices = Invoice::query().order_by(Invoice::id.desc()).get().await?;
    let mut unpaid_invoices = 0u64;
    let mut overdue_invoices = 0u64;
    let mut paid_invoices = 0u64;
    let mut unpaid_total = 0.0f64;
    let mut overdue_total = 0.0f64;
    for inv in &all_invoices {
        match inv.status {
            InvoiceStatus::Unpaid => {
                unpaid_invoices += 1;
                unpaid_total += dec_to_f64(&inv.total_amount);
            }
            InvoiceStatus::Overdue => {
                overdue_invoices += 1;
                overdue_total += dec_to_f64(&inv.total_amount);
            }
            InvoiceStatus::Paid => {
                paid_invoices += 1;
            }
            _ => {}
        }
    }

    let app_url = laravel::config().app.url.trim_end_matches('/').to_string();
    let recent_invoices: Vec<RecentInvoiceRow> = all_invoices
        .into_iter()
        .filter(|inv| matches!(inv.status, InvoiceStatus::Unpaid | InvoiceStatus::Overdue))
        .take(8)
        .map(|inv| {
            let (name, code) = customer_map
                .get(&inv.customer_id)
                .cloned()
                .unwrap_or_else(|| ("-".to_string(), "-".to_string()));
            RecentInvoiceRow {
                id: inv.id,
                invoice_number: inv.invoice_number,
                customer_id: inv.customer_id,
                customer_name: name,
                customer_code: code,
                total_amount: inv.total_amount.to_string(),
                status: inv.status,
                due_date: inv.due_date.to_string(),
                smart_payment_url: format!("{app_url}/bayar/{}", inv.public_token),
            }
        })
        .collect();

    let paid_payments = Payment::query()
        .filter(Payment::status.eq(PaymentStatus::Paid))
        .get()
        .await?;

    let mut paid_gross = 0.0f64;
    let mut paid_fee = 0.0f64;
    let mut paid_net = 0.0f64;
    let months = last_6_months_jakarta();
    let mut rev_by_month: HashMap<String, (f64, f64, f64, usize)> = HashMap::new();

    for p in &paid_payments {
        let g = dec_to_f64(&p.amount);
        let f = dec_to_f64(&p.gateway_fee);
        let n = dec_to_f64(&p.net_amount);
        paid_gross += g;
        paid_fee += f;
        paid_net += n;

        let ts = p.paid_at.unwrap_or(p.created_at);
        if let Ok(local) = ts.in_tz("Asia/Jakarta") {
            let key = format!("{:04}-{:02}", local.year(), local.month());
            let entry = rev_by_month.entry(key).or_insert((0.0, 0.0, 0.0, 0));
            entry.0 += g;
            entry.1 += f;
            entry.2 += n;
            entry.3 += 1;
        }
    }

    let monthly_revenue: Vec<MonthlyRevenuePoint> = months
        .into_iter()
        .map(|(k, label)| {
            let (gross, fee, net, tx_count) = rev_by_month.get(&k).copied().unwrap_or((0.0, 0.0, 0.0, 0));
            MonthlyRevenuePoint {
                key: k,
                label,
                gross,
                fee,
                net,
                tx_count,
            }
        })
        .collect();

    let health = system_health::health_snapshot().await.ok();

    Ok(Json(serde_json::json!({
        "metrics": {
            "total_customers": total_customers,
            "active_subscriptions": active_subscriptions,
            "isolated_subscriptions": isolated_subscriptions,
            "pending_installation": pending_installation,
            "unpaid_invoices": unpaid_invoices,
            "overdue_invoices": overdue_invoices,
            "paid_invoices": paid_invoices,
            "unpaid_total": unpaid_total,
            "overdue_total": overdue_total,
            "open_tickets": open_tickets,
            "active_routers": active_routers,
            "online_routers": online_routers,
            "offline_routers": offline_routers,
            "pending_sync_count": pending_sync_count,
            "active_packages": active_packages,
            "paid_gross": paid_gross,
            "paid_fee": paid_fee,
            "paid_net": paid_net,
        },
        "monthly_revenue": monthly_revenue,
        "recent_invoices": recent_invoices,
        "automation": {
            "scheduler_status": health.as_ref().map(|h| h.scheduler.status.as_str()).unwrap_or("unknown"),
            "worker_status": health.as_ref().map(|h| h.queue_worker.status.as_str()).unwrap_or("unknown"),
            "failed_jobs": health.as_ref().map(|h| h.queue_failed_jobs).unwrap_or(0),
            "needs_attention": health.as_ref().is_some_and(|h| {
                h.scheduler.status != "healthy" || h.queue_worker.status != "healthy" || h.queue_failed_jobs > 0
            }),
        },
        "permissions": {
            "can_manage_finance": matches!(actor.role, UserRole::SuperAdmin | UserRole::Finance),
            "can_manage_noc": matches!(actor.role, UserRole::SuperAdmin | UserRole::Noc),
        }
    }))
    .into_response())
}
