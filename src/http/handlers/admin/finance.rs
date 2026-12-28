use std::collections::HashMap;

use laravel::http::Download;
use laravel::inertia::{self, Page, props};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::time::civil::Date;
use serde::Serialize;

use crate::actions::{billing, spreadsheets};
use crate::models::{Customer, Invoice, Payment, PaymentStatus, User};

#[laravel::query]
pub struct FinanceFilters {
    pub from: Option<Date>,
    pub to: Option<Date>,
    pub gateway: Option<String>,
    pub search: Option<String>,
    pub sort: Option<String>,
    pub dir: Option<String>,
    #[default = 1]
    #[validate(min_value(1))]
    pub page: u32,
}

#[derive(Serialize)]
struct GatewaySummary {
    gateway: String,
    tx_count: usize,
    gross: String,
    fee: String,
    net: String,
}

#[derive(Serialize)]
struct FinancePaymentRow {
    id: i64,
    payment_code: String,
    invoice_id: i64,
    invoice_number: String,
    customer_name: String,
    gateway: String,
    amount: String,
    gateway_fee: String,
    net_amount: String,
    paid_at: Option<String>,
    recorded_by: Option<String>,
}

pub async fn index(Query(filters): Query<FinanceFilters>) -> laravel::Result<Page> {
    let gateway_filter = filters.gateway.unwrap_or_default().trim().to_string();
    let search = filters.search.unwrap_or_default().trim().to_string();
    let (sort_key, sort_dir) = crate::http::handlers::parse_sort(
        filters.sort.as_deref(),
        filters.dir.as_deref(),
        &[
            "paid_at",
            "payment_code",
            "customer_name",
            "gateway",
            "amount",
            "gateway_fee",
            "net_amount",
        ],
    );

    let invoices: HashMap<i64, Invoice> = Invoice::all().await?.into_iter().map(|i| (i.id, i)).collect();
    let customers: HashMap<i64, Customer> = Customer::all().await?.into_iter().map(|c| (c.id, c)).collect();
    let users: HashMap<i64, User> = User::all().await?.into_iter().map(|u| (u.id, u)).collect();

    let mut payments = Payment::query()
        .filter(Payment::status.eq(PaymentStatus::Paid))
        .order_by(Payment::paid_at.desc())
        .get()
        .await?;

    payments.retain(|p| {
        let Some(paid_at) = p.paid_at else {
            return filters.from.is_none() && filters.to.is_none();
        };
        let paid_date = paid_at
            .in_tz("Asia/Jakarta")
            .unwrap_or_else(|_| paid_at.in_tz("UTC").expect("utc"))
            .date();
        let ok_from = filters.from.is_none_or(|f| paid_date >= f);
        let ok_to = filters.to.is_none_or(|t| paid_date <= t);
        ok_from && ok_to
    });

    if !gateway_filter.is_empty() {
        payments.retain(|p| p.gateway == gateway_filter);
    }

    if !search.is_empty() {
        let q = search.to_lowercase();
        payments.retain(|p| {
            let inv = invoices.get(&p.invoice_id);
            let cust_name = inv
                .and_then(|i| customers.get(&i.customer_id))
                .map(|c| c.full_name.as_str())
                .unwrap_or("");
            p.payment_code.to_lowercase().contains(&q)
                || p.gateway.to_lowercase().contains(&q)
                || inv.is_some_and(|i| i.invoice_number.to_lowercase().contains(&q))
                || cust_name.to_lowercase().contains(&q)
        });
    }

    let mut gross_total = Decimal::from(0);
    let mut fee_total = Decimal::from(0);
    let mut net_total = Decimal::from(0);
    let mut by_gateway_map: HashMap<String, (usize, Decimal, Decimal, Decimal)> = HashMap::new();

    for p in &payments {
        gross_total += p.amount.clone();
        fee_total += p.gateway_fee.clone();
        net_total += p.net_amount.clone();

        let entry = by_gateway_map.entry(p.gateway.clone()).or_insert((
            0,
            Decimal::from(0),
            Decimal::from(0),
            Decimal::from(0),
        ));
        entry.0 += 1;
        entry.1 += p.amount.clone();
        entry.2 += p.gateway_fee.clone();
        entry.3 += p.net_amount.clone();
    }

    let mut by_gateway: Vec<GatewaySummary> = by_gateway_map
        .into_iter()
        .map(|(gateway, (tx_count, gross, fee, net))| GatewaySummary {
            gateway,
            tx_count,
            gross: gross.to_string(),
            fee: fee.to_string(),
            net: net.to_string(),
        })
        .collect();
    by_gateway.sort_by(|a, b| a.gateway.cmp(&b.gateway));

    if !sort_key.is_empty() {
        use crate::http::handlers::{apply_sort_dir, cmp_str_ci};
        payments.sort_by(|a, b| {
            let ord = match sort_key.as_str() {
                "paid_at" => a.paid_at.cmp(&b.paid_at),
                "payment_code" => cmp_str_ci(&a.payment_code, &b.payment_code),
                "customer_name" => {
                    let ca = invoices
                        .get(&a.invoice_id)
                        .and_then(|i| customers.get(&i.customer_id))
                        .map(|c| c.full_name.as_str())
                        .unwrap_or("");
                    let cb = invoices
                        .get(&b.invoice_id)
                        .and_then(|i| customers.get(&i.customer_id))
                        .map(|c| c.full_name.as_str())
                        .unwrap_or("");
                    cmp_str_ci(ca, cb)
                }
                "gateway" => cmp_str_ci(&a.gateway, &b.gateway),
                "amount" => a.amount.cmp(&b.amount),
                "gateway_fee" => a.gateway_fee.cmp(&b.gateway_fee),
                "net_amount" => a.net_amount.cmp(&b.net_amount),
                _ => std::cmp::Ordering::Equal,
            };
            apply_sort_dir(ord, &sort_dir).then_with(|| b.id.cmp(&a.id))
        });
    }

    let total = payments.len();
    let per_page: usize = 25;
    let last_page = total.div_ceil(per_page).max(1);
    let page = (filters.page as usize).clamp(1, last_page);
    let start = (page - 1) * per_page;

    let rows: Vec<FinancePaymentRow> = payments
        .into_iter()
        .skip(start)
        .take(per_page)
        .map(|p| {
            let inv = invoices.get(&p.invoice_id);
            let cust_name = inv
                .and_then(|i| customers.get(&i.customer_id))
                .map(|c| c.full_name.clone())
                .unwrap_or_else(|| "-".to_string());

            FinancePaymentRow {
                id: p.id,
                payment_code: p.payment_code,
                invoice_id: p.invoice_id,
                invoice_number: inv.map(|i| i.invoice_number.clone()).unwrap_or_else(|| "-".to_string()),
                customer_name: cust_name,
                gateway: p.gateway,
                amount: p.amount.to_string(),
                gateway_fee: p.gateway_fee.to_string(),
                net_amount: p.net_amount.to_string(),
                paid_at: p.paid_at.map(|t| t.to_string()),
                recorded_by: p
                    .recorded_by_user_id
                    .and_then(|uid| users.get(&uid))
                    .map(|u| u.name.clone()),
            }
        })
        .collect();

    Ok(inertia::render(
        "Admin/Finance/Index",
        props! {
            totals => serde_json::json!({
                "gross_total": gross_total.to_string(),
                "fee_total": fee_total.to_string(),
                "net_total": net_total.to_string(),
                "tx_count": total,
            }),
            by_gateway,
            payments => rows,
            pagination => serde_json::json!({
                "total": total,
                "per_page": per_page,
                "current_page": page,
                "last_page": last_page,
            }),
            from => filters.from.map(|d| d.to_string()).unwrap_or_default(),
            to => filters.to.map(|d| d.to_string()).unwrap_or_default(),
            gateway => gateway_filter,
            search => search,
            sort => sort_key,
            dir => sort_dir,
        },
    ))
}

pub async fn export(Query(filters): Query<FinanceFilters>) -> laravel::Result<Download> {
    let bytes = spreadsheets::export_finance_xlsx(filters.from, filters.to).await?;
    let today = billing::today_jakarta();
    let filename = format!(
        "finance-report-{:04}{:02}{:02}.xlsx",
        today.year(),
        today.month(),
        today.day()
    );

    Ok(Download::new(filename, bytes))
}
