use std::collections::HashMap;

use laravel::prelude::*;
use serde::Serialize;

use crate::models::{Customer, Invoice, InvoiceStatus, Package, Payment, PaymentStatus, Subscription};

#[laravel::query]
pub struct MobileInvoiceFilters {
    pub status: Option<String>,
    pub search: Option<String>,
    #[default = 1]
    #[validate(min_value(1))]
    pub page: u32,
}

#[derive(Serialize)]
struct MobileInvoiceRow {
    id: i64,
    invoice_number: String,
    customer_id: i64,
    customer_code: String,
    customer_name: String,
    customer_phone: String,
    package_name: String,
    billing_period_start: String,
    billing_period_end: String,
    total_amount: String,
    status: InvoiceStatus,
    latest_payment_status: Option<PaymentStatus>,
    due_date: String,
    paid_at: Option<String>,
    smart_payment_url: String,
}

pub async fn index(Query(filters): Query<MobileInvoiceFilters>) -> laravel::Result<Response> {
    let status_filter = filters.status.unwrap_or_default().trim().to_string();
    let search = filters.search.unwrap_or_default().trim().to_string();

    let customers: HashMap<i64, Customer> = Customer::all().await?.into_iter().map(|c| (c.id, c)).collect();
    let subscriptions: HashMap<i64, Subscription> = Subscription::all().await?.into_iter().map(|s| (s.id, s)).collect();
    let packages: HashMap<i64, Package> = Package::all().await?.into_iter().map(|p| (p.id, p)).collect();

    let mut latest_payments: HashMap<i64, PaymentStatus> = HashMap::new();
    for payment in Payment::query().order_by(Payment::id.desc()).get().await? {
        latest_payments.entry(payment.invoice_id).or_insert(payment.status);
    }

    let mut invoices = Invoice::query().order_by(Invoice::id.desc()).get().await?;

    if !status_filter.is_empty() && status_filter != "all" {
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

    let total = invoices.len();
    let per_page: usize = 25;
    let last_page = total.div_ceil(per_page).max(1);
    let page = (filters.page as usize).clamp(1, last_page);
    let start = (page - 1) * per_page;

    let app_url = laravel::config().app.url.trim_end_matches('/').to_string();
    let rows: Vec<MobileInvoiceRow> = invoices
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

            MobileInvoiceRow {
                id: inv.id,
                invoice_number: inv.invoice_number,
                customer_id: inv.customer_id,
                customer_code: cust.map(|c| c.customer_code.clone()).unwrap_or_default(),
                customer_name: cust.map(|c| c.full_name.clone()).unwrap_or_else(|| "-".to_string()),
                customer_phone: cust.map(|c| c.phone_whatsapp.clone()).unwrap_or_default(),
                package_name: pkg_name,
                billing_period_start: inv.billing_period_start.to_string(),
                billing_period_end: inv.billing_period_end.to_string(),
                total_amount: inv.total_amount.to_string(),
                status: inv.status,
                latest_payment_status: latest_payments.get(&inv.id).copied(),
                due_date: inv.due_date.to_string(),
                paid_at: inv.paid_at.map(|t| t.to_string()),
                smart_payment_url: format!("{app_url}/bayar/{}", inv.public_token),
            }
        })
        .collect();

    Ok(Json(serde_json::json!({
        "invoices": rows,
        "pagination": {
            "total": total,
            "per_page": per_page,
            "current_page": page,
            "last_page": last_page,
        },
    }))
    .into_response())
}
