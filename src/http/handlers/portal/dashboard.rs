use std::collections::HashMap;

use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use serde::Serialize;

use crate::actions::billing;
use crate::models::{
    CompanySetting, Customer, Invoice, InvoiceStatus, MikrotikRouter, Package, PppoeUsageLog,
    Subscription, SubscriptionStatus, Ticket, User,
};

#[derive(Serialize)]
struct SubscriptionSummary {
    id: i64,
    service_username: String,
    static_ip_address: Option<String>,
    package_name: String,
    download_mbps: i32,
    upload_mbps: i32,
    monthly_price: String,
    tax_percent: String,
    router_name: String,
    router_reachable: bool,
    status: SubscriptionStatus,
    mikrotik_sync_status: String,
    next_billing_date: String,
    month_rx_bytes: i64,
    month_tx_bytes: i64,
    month_total_bytes: i64,
}

#[derive(Serialize)]
struct InvoiceSummary {
    id: i64,
    invoice_number: String,
    billing_period_start: String,
    billing_period_end: String,
    total_amount: String,
    status: InvoiceStatus,
    due_date: String,
    paid_at: Option<String>,
}

#[derive(Serialize)]
struct RecentTicketRow {
    id: i64,
    ticket_number: String,
    subject: String,
    status: String,
    priority: String,
    updated_at: String,
}

pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let customer = Customer::query()
        .filter(Customer::user_id.eq(user.id))
        .first()
        .await?;
    let company = CompanySetting::current().await?;

    let mut subscriptions = Vec::new();
    let mut recent_invoices = Vec::new();
    let mut recent_tickets = Vec::new();
    let mut open_tickets_count: u64 = 0;
    let mut unpaid_total: f64 = 0.0;
    let mut paid_count: u64 = 0;
    let mut total_month_bytes: i64 = 0;
    let mut active_invoice: Option<InvoiceSummary> = None;

    if let Some(ref c) = customer {
        let sub_list = Subscription::query()
            .filter(Subscription::customer_id.eq(c.id))
            .order_by(Subscription::id.desc())
            .get()
            .await?;

        let pkg_map: HashMap<i64, Package> = Package::all()
            .await?
            .into_iter()
            .map(|p| (p.id, p))
            .collect();
        let router_map: HashMap<i64, MikrotikRouter> = MikrotikRouter::all()
            .await?
            .into_iter()
            .map(|r| (r.id, r))
            .collect();

        let today = billing::today_jakarta();
        let month_prefix = format!("{:04}-{:02}-", today.year(), today.month());
        let usage_logs = PppoeUsageLog::all().await.unwrap_or_default();
        let mut usage_by_sub: HashMap<i64, (i64, i64)> = HashMap::new();
        for u in usage_logs {
            if u.recorded_date.to_string().starts_with(&month_prefix) {
                let entry = usage_by_sub.entry(u.subscription_id).or_insert((0, 0));
                entry.0 += u.rx_bytes_delta.max(0);
                entry.1 += u.tx_bytes_delta.max(0);
            }
        }

        for s in sub_list {
            let pkg = pkg_map.get(&s.package_id);
            let rtr = router_map.get(&s.mikrotik_router_id);
            let (rx, tx) = usage_by_sub.get(&s.id).copied().unwrap_or((0, 0));
            let tot = rx + tx;
            total_month_bytes += tot;

            subscriptions.push(SubscriptionSummary {
                id: s.id,
                service_username: s.service_username,
                static_ip_address: s.static_ip_address,
                package_name: pkg.map(|p| p.name.clone()).unwrap_or_else(|| "-".to_string()),
                download_mbps: pkg.map(|p| p.speed_download_mbps).unwrap_or(0),
                upload_mbps: pkg.map(|p| p.speed_upload_mbps).unwrap_or(0),
                monthly_price: pkg
                    .map(|p| p.price.to_string())
                    .unwrap_or_else(|| "0".to_string()),
                tax_percent: pkg
                    .map(|p| p.tax_rate.to_string())
                    .unwrap_or_else(|| "0".to_string()),
                router_name: rtr.map(|r| r.name.clone()).unwrap_or_else(|| "-".to_string()),
                router_reachable: rtr.is_some_and(|r| r.is_reachable),
                status: s.status,
                mikrotik_sync_status: s.mikrotik_sync_status,
                next_billing_date: s.next_billing_date.to_string(),
                month_rx_bytes: rx,
                month_tx_bytes: tx,
                month_total_bytes: tot,
            });
        }

        let all_invs = Invoice::query()
            .filter(Invoice::customer_id.eq(c.id))
            .order_by(Invoice::id.desc())
            .get()
            .await?;

        let mut overdue_pick: Option<InvoiceSummary> = None;
        let mut unpaid_pick: Option<InvoiceSummary> = None;

        for inv in all_invs {
            let summary = InvoiceSummary {
                id: inv.id,
                invoice_number: inv.invoice_number,
                billing_period_start: inv.billing_period_start.to_string(),
                billing_period_end: inv.billing_period_end.to_string(),
                total_amount: inv.total_amount.to_string(),
                status: inv.status,
                due_date: inv.due_date.to_string(),
                paid_at: inv.paid_at.map(|t| t.to_string()),
            };

            match inv.status {
                InvoiceStatus::Overdue => {
                    unpaid_total += inv.total_amount.to_string().parse::<f64>().unwrap_or(0.0);
                    if overdue_pick.is_none() {
                        overdue_pick = Some(InvoiceSummary {
                            id: summary.id,
                            invoice_number: summary.invoice_number.clone(),
                            billing_period_start: summary.billing_period_start.clone(),
                            billing_period_end: summary.billing_period_end.clone(),
                            total_amount: summary.total_amount.clone(),
                            status: summary.status,
                            due_date: summary.due_date.clone(),
                            paid_at: summary.paid_at.clone(),
                        });
                    }
                }
                InvoiceStatus::Unpaid => {
                    unpaid_total += inv.total_amount.to_string().parse::<f64>().unwrap_or(0.0);
                    if unpaid_pick.is_none() {
                        unpaid_pick = Some(InvoiceSummary {
                            id: summary.id,
                            invoice_number: summary.invoice_number.clone(),
                            billing_period_start: summary.billing_period_start.clone(),
                            billing_period_end: summary.billing_period_end.clone(),
                            total_amount: summary.total_amount.clone(),
                            status: summary.status,
                            due_date: summary.due_date.clone(),
                            paid_at: summary.paid_at.clone(),
                        });
                    }
                }
                InvoiceStatus::Paid => paid_count += 1,
                _ => {}
            }

            if recent_invoices.len() < 10 {
                recent_invoices.push(summary);
            }
        }
        active_invoice = overdue_pick.or(unpaid_pick);

        let all_tickets = Ticket::query()
            .filter(Ticket::customer_id.eq(c.id))
            .order_by(Ticket::id.desc())
            .get()
            .await?;

        open_tickets_count = all_tickets
            .iter()
            .filter(|t| matches!(t.status.as_str(), "open" | "in_progress" | "waiting_customer"))
            .count() as u64;

        recent_tickets = all_tickets
            .into_iter()
            .take(3)
            .map(|t| RecentTicketRow {
                id: t.id,
                ticket_number: t.ticket_number,
                subject: t.subject,
                status: t.status,
                priority: t.priority,
                updated_at: t.updated_at.to_string(),
            })
            .collect();
    }

    Ok(inertia::render(
        "Portal/Dashboard",
        props! {
            customer => customer.map(|c| serde_json::json!({
                "id": c.id,
                "customer_code": c.customer_code,
                "full_name": c.full_name,
                "phone_whatsapp": c.phone_whatsapp,
                "email": c.email,
                "installation_address": c.installation_address,
            })),
            subscriptions,
            recent_invoices,
            active_invoice,
            recent_tickets,
            open_tickets_count,
            unpaid_total,
            paid_count,
            total_month_bytes,
            company => serde_json::json!({
                "company_name": company.company_name,
                "company_phone": company.company_phone,
                "company_address": company.company_address,
            }),
        },
    ))
}
