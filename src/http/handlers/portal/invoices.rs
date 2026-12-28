use std::collections::HashMap;

use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use serde::Serialize;

use crate::models::{
    CompanySetting, Customer, Invoice, InvoicePolicy, InvoiceStatus, Package, Payment, PaymentStatus, Subscription,
    User,
};

#[laravel::query]
pub struct PortalInvoiceFilters {
    pub status: Option<String>,
    pub search: Option<String>,
    pub sort: Option<String>,
    pub dir: Option<String>,
    #[default = 1]
    #[validate(min_value(1))]
    pub page: u32,
}

#[derive(Serialize)]
struct PortalInvoiceRow {
    id: i64,
    invoice_number: String,
    package_name: String,
    billing_period_start: String,
    billing_period_end: String,
    total_amount: String,
    status: InvoiceStatus,
    due_date: String,
    paid_at: Option<String>,
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<PortalInvoiceFilters>,
) -> laravel::Result<Page> {
    let status_filter = filters.status.unwrap_or_default().trim().to_string();
    let search = filters.search.unwrap_or_default().trim().to_string();
    let (sort_key, sort_dir) = crate::http::handlers::parse_sort(
        filters.sort.as_deref(),
        filters.dir.as_deref(),
        &[
            "invoice_number",
            "package_name",
            "billing_period_start",
            "due_date",
            "total_amount",
            "status",
        ],
    );

    let customer = Customer::query().filter(Customer::user_id.eq(user.id)).first().await?;

    let (rows, unpaid_amount, paid_amount, total_invoices, total, page, last_page) = if let Some(ref cust) = customer {
        let subs: HashMap<i64, Subscription> = Subscription::query()
            .filter(Subscription::customer_id.eq(cust.id))
            .get()
            .await?
            .into_iter()
            .map(|s| (s.id, s))
            .collect();
        let packages: HashMap<i64, Package> = Package::all().await?.into_iter().map(|p| (p.id, p)).collect();

        let all_invoices = Invoice::query()
            .filter(Invoice::customer_id.eq(cust.id))
            .order_by(Invoice::id.desc())
            .get()
            .await?;

        let total_invoices = all_invoices.len();
        let mut unpaid_amount = Decimal::from(0);
        let mut paid_amount = Decimal::from(0);
        for inv in &all_invoices {
            match inv.status {
                InvoiceStatus::Unpaid | InvoiceStatus::Overdue => {
                    unpaid_amount += inv.total_amount.clone();
                }
                InvoiceStatus::Paid => {
                    paid_amount += inv.total_amount.clone();
                }
                InvoiceStatus::Cancelled => {}
            }
        }

        let mut filtered = all_invoices;
        if !status_filter.is_empty() {
            filtered.retain(|inv| {
                serde_json::to_string(&inv.status)
                    .map(|v| v.trim_matches('"') == status_filter)
                    .unwrap_or(false)
            });
        }
        if !search.is_empty() {
            let q = search.to_lowercase();
            filtered.retain(|inv| {
                let pkg_name = subs
                    .get(&inv.subscription_id)
                    .and_then(|s| packages.get(&s.package_id))
                    .map(|p| p.name.as_str())
                    .unwrap_or("");
                inv.invoice_number.to_lowercase().contains(&q) || pkg_name.to_lowercase().contains(&q)
            });
        }

        if !sort_key.is_empty() {
            use crate::http::handlers::{apply_sort_dir, cmp_str_ci};
            filtered.sort_by(|a, b| {
                let ord = match sort_key.as_str() {
                    "invoice_number" => cmp_str_ci(&a.invoice_number, &b.invoice_number),
                    "package_name" => {
                        let pa = subs
                            .get(&a.subscription_id)
                            .and_then(|s| packages.get(&s.package_id))
                            .map(|p| p.name.as_str())
                            .unwrap_or("Internet");
                        let pb = subs
                            .get(&b.subscription_id)
                            .and_then(|s| packages.get(&s.package_id))
                            .map(|p| p.name.as_str())
                            .unwrap_or("Internet");
                        cmp_str_ci(pa, pb)
                    }
                    "billing_period_start" => a.billing_period_start.cmp(&b.billing_period_start),
                    "due_date" => a.due_date.cmp(&b.due_date),
                    "total_amount" => a.total_amount.cmp(&b.total_amount),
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

        let total = filtered.len();
        let per_page: usize = 12;
        let last_page = total.div_ceil(per_page).max(1);
        let page = (filters.page as usize).clamp(1, last_page);
        let start = (page - 1) * per_page;

        let rows: Vec<PortalInvoiceRow> = filtered
            .into_iter()
            .skip(start)
            .take(per_page)
            .map(|inv| {
                let pkg_name = subs
                    .get(&inv.subscription_id)
                    .and_then(|s| packages.get(&s.package_id))
                    .map(|p| p.name.clone())
                    .unwrap_or_else(|| "Internet".to_string());

                PortalInvoiceRow {
                    id: inv.id,
                    invoice_number: inv.invoice_number,
                    package_name: pkg_name,
                    billing_period_start: inv.billing_period_start.to_string(),
                    billing_period_end: inv.billing_period_end.to_string(),
                    total_amount: inv.total_amount.to_string(),
                    status: inv.status,
                    due_date: inv.due_date.to_string(),
                    paid_at: inv.paid_at.map(|t| t.to_string()),
                }
            })
            .collect();

        (
            rows,
            unpaid_amount.to_string(),
            paid_amount.to_string(),
            total_invoices,
            total,
            page,
            last_page,
        )
    } else {
        (Vec::new(), "0".to_string(), "0".to_string(), 0, 0, 1, 1)
    };

    Ok(inertia::render(
        "Portal/Invoices/Index",
        props! {
            invoices => rows,
            summary => serde_json::json!({
                "unpaid_amount": unpaid_amount,
                "paid_amount": paid_amount,
                "total_invoices": total_invoices,
            }),
            pagination => serde_json::json!({
                "total": total,
                "per_page": 12,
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

pub async fn show(Authenticated(user): Authenticated<User>, invoice: Invoice) -> laravel::Result<Page> {
    user.authorize(InvoicePolicy::view, &invoice).await?;

    let customer = Customer::find_or_fail(invoice.customer_id).await?;
    let mut subscription = Subscription::find_or_fail(invoice.subscription_id).await?;
    let package = Package::find_or_fail(subscription.package_id).await?;
    let company = CompanySetting::current().await?;

    let mut invoice = invoice;
    let mut session_error: Option<String> = None;
    if matches!(invoice.status, InvoiceStatus::Unpaid | InvoiceStatus::Overdue)
        && company
            .sumopod_api_key_encrypted
            .as_deref()
            .is_some_and(|k| !k.trim().is_empty())
    {
        match crate::services::sumopod::get_or_create_active_session(&invoice).await {
            Ok(_) => {
                invoice = Invoice::find_or_fail(invoice.id).await?;
                subscription = Subscription::find_or_fail(invoice.subscription_id).await?;
            }
            Err(err) => {
                session_error = Some(err);
            }
        }
    }

    let all_payments = Payment::query()
        .filter(Payment::invoice_id.eq(invoice.id))
        .order_by(Payment::id.desc())
        .get()
        .await?;

    let active_payment = all_payments.iter().find(|p| {
        p.status == PaymentStatus::Pending && p.qris_expires_at.is_none_or(|exp| exp > laravel::now().timestamp())
    });
    let primary_payment = active_payment.or_else(|| all_payments.first());

    Ok(inertia::render(
        "Portal/Invoices/Show",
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
            }),
            customer => serde_json::json!({
                "full_name": customer.full_name,
                "customer_code": customer.customer_code,
                "phone_whatsapp": customer.phone_whatsapp,
                "installation_address": customer.installation_address,
            }),
            service => serde_json::json!({
                "service_username": subscription.service_username,
                "package_name": package.name,
                "speed_label": format!("{}M / {}M", package.speed_download_mbps, package.speed_upload_mbps),
                "status": subscription.status,
                "mikrotik_sync_status": subscription.mikrotik_sync_status,
            }),
            payment => primary_payment.map(|p| serde_json::json!({
                "payment_code": p.payment_code,
                "gateway": p.gateway,
                "amount": p.amount.to_string(),
                "status": p.status,
                "qris_string": p.qris_string,
                "payment_url": p.payment_url,
                "qris_expires_at": p.qris_expires_at.map(|t| t.to_string()),
                "paid_at": p.paid_at.map(|t| t.to_string()),
            })),
            payment_history => all_payments.iter().map(|p| serde_json::json!({
                "id": p.id,
                "attempt_number": p.attempt_number,
                "payment_code": p.payment_code,
                "gateway": p.gateway,
                "amount": p.amount.to_string(),
                "status": p.status,
                "paid_at": p.paid_at.map(|t| t.to_string()),
                "created_at": p.created_at.to_string(),
            })).collect::<Vec<_>>(),
            session_error => session_error,
            company => serde_json::json!({
                "company_name": company.company_name,
                "company_phone": company.company_phone,
                "company_address": company.company_address,
            }),
        },
    ))
}
