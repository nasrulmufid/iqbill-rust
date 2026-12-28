use std::collections::HashMap;

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::models::{Customer, Invoice, InvoiceStatus, MikrotikRouter, Package, Payment, PaymentStatus, Subscription};

#[laravel::query]
pub struct InvoiceFilters {
    pub status: Option<String>,
    pub search: Option<String>,
    pub sort: Option<String>,
    pub dir: Option<String>,
    #[default = 1]
    #[validate(min_value(1))]
    pub page: u32,
}

#[derive(Serialize)]
struct InvoiceRow {
    id: i64,
    invoice_number: String,
    customer_id: i64,
    customer_code: String,
    customer_name: String,
    package_name: String,
    billing_period_start: String,
    billing_period_end: String,
    total_amount: String,
    status: InvoiceStatus,
    latest_payment_status: Option<PaymentStatus>,
    payment_attempt_count: i32,
    due_date: String,
    paid_at: Option<String>,
    smart_payment_url: String,
}

pub async fn index(Query(filters): Query<InvoiceFilters>) -> laravel::Result<Page> {
    let status_filter = filters.status.unwrap_or_default().trim().to_string();
    let search = filters.search.unwrap_or_default().trim().to_string();
    let (sort_key, sort_dir) = crate::http::handlers::parse_sort(
        filters.sort.as_deref(),
        filters.dir.as_deref(),
        &[
            "invoice_number",
            "customer_name",
            "package_name",
            "total_amount",
            "due_date",
            "status",
        ],
    );

    let customers: HashMap<i64, Customer> = Customer::all().await?.into_iter().map(|c| (c.id, c)).collect();
    let subscriptions: HashMap<i64, Subscription> = Subscription::all().await?.into_iter().map(|s| (s.id, s)).collect();
    let packages: HashMap<i64, Package> = Package::all().await?.into_iter().map(|p| (p.id, p)).collect();

    let mut latest_payments: HashMap<i64, PaymentStatus> = HashMap::new();
    for payment in Payment::query().order_by(Payment::id.desc()).get().await? {
        latest_payments.entry(payment.invoice_id).or_insert(payment.status);
    }

    let mut invoices = Invoice::query().order_by(Invoice::id.desc()).get().await?;

    if !status_filter.is_empty() {
        invoices.retain(|inv| {
            serde_json::to_string(&inv.status)
                .map(|v| v.trim_matches('"') == status_filter)
                .unwrap_or(false)
        });
    }

    if !search.is_empty() {
        let q = search.to_lowercase();
        invoices.retain(|inv| {
            let cust = customers.get(&inv.customer_id);
            let pkg_name = subscriptions
                .get(&inv.subscription_id)
                .and_then(|s| packages.get(&s.package_id))
                .map(|p| p.name.as_str())
                .unwrap_or("");
            inv.invoice_number.to_lowercase().contains(&q)
                || pkg_name.to_lowercase().contains(&q)
                || cust.is_some_and(|c| {
                    c.full_name.to_lowercase().contains(&q) || c.customer_code.to_lowercase().contains(&q)
                })
        });
    }

    if !sort_key.is_empty() {
        use crate::http::handlers::{apply_sort_dir, cmp_str_ci};
        invoices.sort_by(|a, b| {
            let ord = match sort_key.as_str() {
                "invoice_number" => cmp_str_ci(&a.invoice_number, &b.invoice_number),
                "customer_name" => {
                    let ca = customers
                        .get(&a.customer_id)
                        .map(|c| c.full_name.as_str())
                        .unwrap_or("");
                    let cb = customers
                        .get(&b.customer_id)
                        .map(|c| c.full_name.as_str())
                        .unwrap_or("");
                    cmp_str_ci(ca, cb)
                }
                "package_name" => {
                    let pa = subscriptions
                        .get(&a.subscription_id)
                        .and_then(|s| packages.get(&s.package_id))
                        .map(|p| p.name.as_str())
                        .unwrap_or("");
                    let pb = subscriptions
                        .get(&b.subscription_id)
                        .and_then(|s| packages.get(&s.package_id))
                        .map(|p| p.name.as_str())
                        .unwrap_or("");
                    cmp_str_ci(pa, pb)
                }
                "total_amount" => a.total_amount.cmp(&b.total_amount),
                "due_date" => a.due_date.cmp(&b.due_date),
                "status" => {
                    let sa = serde_json::to_string(&a.status).unwrap_or_default();
                    let sb = serde_json::to_string(&b.status).unwrap_or_default();
                    sa.cmp(&sb)
                }
                _ => std::cmp::Ordering::Equal,
            };
            apply_sort_dir(ord, &sort_dir).then_with(|| b.id.cmp(&a.id))
        });
    }

    let total = invoices.len();
    let per_page: usize = 20;
    let last_page = total.div_ceil(per_page).max(1);
    let page = (filters.page as usize).clamp(1, last_page);
    let start = (page - 1) * per_page;

    let app_url = laravel::config().app.url.trim_end_matches('/').to_string();
    let rows: Vec<InvoiceRow> = invoices
        .into_iter()
        .skip(start)
        .take(per_page)
        .map(|inv| {
            let cust = customers.get(&inv.customer_id);
            let pkg_name = subscriptions
                .get(&inv.subscription_id)
                .and_then(|s| packages.get(&s.package_id))
                .map(|p| p.name.clone())
                .unwrap_or_else(|| "-".to_string());
            let latest_payment_status = latest_payments.get(&inv.id).copied();

            InvoiceRow {
                id: inv.id,
                invoice_number: inv.invoice_number,
                customer_id: inv.customer_id,
                customer_code: cust.map(|c| c.customer_code.clone()).unwrap_or_default(),
                customer_name: cust.map(|c| c.full_name.clone()).unwrap_or_else(|| "-".to_string()),
                package_name: pkg_name,
                billing_period_start: inv.billing_period_start.to_string(),
                billing_period_end: inv.billing_period_end.to_string(),
                total_amount: inv.total_amount.to_string(),
                status: inv.status,
                latest_payment_status,
                payment_attempt_count: inv.payment_attempt_count,
                due_date: inv.due_date.to_string(),
                paid_at: inv.paid_at.map(|t| t.to_string()),
                smart_payment_url: format!("{app_url}/bayar/{}", inv.public_token),
            }
        })
        .collect();

    Ok(inertia::render(
        "Admin/Invoices/Index",
        props! {
            invoices => rows,
            pagination => serde_json::json!({
                "total": total,
                "per_page": per_page,
                "current_page": page,
                "last_page": last_page,
            }),
            status => status_filter,
            search => search,
            sort => sort_key,
            dir => sort_dir,
        },
    ))
}

#[derive(Serialize)]
struct PaymentAttemptRow {
    id: i64,
    attempt_number: i32,
    payment_code: String,
    external_reference: Option<String>,
    gateway: String,
    amount: String,
    gateway_fee: String,
    net_amount: String,
    status: PaymentStatus,
    paid_at: Option<String>,
}

pub async fn show(invoice: Invoice) -> laravel::Result<Page> {
    let customer = Customer::find_or_fail(invoice.customer_id).await?;
    let subscription = Subscription::find_or_fail(invoice.subscription_id).await?;
    let package = Package::find_or_fail(subscription.package_id).await?;
    let router = MikrotikRouter::find_or_fail(subscription.mikrotik_router_id).await?;

    let payments: Vec<PaymentAttemptRow> = Payment::query()
        .filter(Payment::invoice_id.eq(invoice.id))
        .order_by(Payment::attempt_number.asc())
        .get()
        .await?
        .into_iter()
        .map(|p| PaymentAttemptRow {
            id: p.id,
            attempt_number: p.attempt_number,
            payment_code: p.payment_code,
            external_reference: p.external_reference,
            gateway: p.gateway,
            amount: p.amount.to_string(),
            gateway_fee: p.gateway_fee.to_string(),
            net_amount: p.net_amount.to_string(),
            status: p.status,
            paid_at: p.paid_at.map(|t| t.to_string()),
        })
        .collect();

    Ok(inertia::render(
        "Admin/Invoices/Show",
        props! {
            invoice => serde_json::json!({
                "id": invoice.id,
                "invoice_number": invoice.invoice_number,
                "public_token": invoice.public_token,
                "billing_period_start": invoice.billing_period_start.to_string(),
                "billing_period_end": invoice.billing_period_end.to_string(),
                "subtotal": invoice.subtotal.to_string(),
                "tax_amount": invoice.tax_amount.to_string(),
                "gateway_fee_charged": invoice.gateway_fee_charged.to_string(),
                "total_amount": invoice.total_amount.to_string(),
                "status": invoice.status,
                "due_date": invoice.due_date.to_string(),
                "paid_at": invoice.paid_at.map(|t| t.to_string()),
                "cancelled_reason": invoice.cancelled_reason,
                "smart_payment_url": format!("{}/bayar/{}", laravel::config().app.url.trim_end_matches('/'), invoice.public_token),
            }),
            customer => serde_json::json!({
                "id": customer.id,
                "customer_code": customer.customer_code,
                "full_name": customer.full_name,
                "phone_whatsapp": customer.phone_whatsapp,
                "installation_address": customer.installation_address,
            }),
            subscription => serde_json::json!({
                "id": subscription.id,
                "service_username": subscription.service_username,
                "status": subscription.status,
                "next_billing_date": subscription.next_billing_date.to_string(),
                "package_name": package.name,
                "router_name": router.name,
            }),
            payments,
        },
    ))
}
