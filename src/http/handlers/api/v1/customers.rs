use std::collections::HashMap;

use laravel::auth::Authenticated;
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde::Serialize;

use crate::actions::billing::{self, RegisterCustomerInput};
use crate::models::{
    Customer, Invoice, InvoiceStatus, MikrotikRouter, Package, PppoeUsageLog, Subscription, SubscriptionStatus, Ticket,
    User,
};

#[laravel::query]
pub struct MobileCustomerFilters {
    pub search: Option<String>,
    pub status: Option<String>,
    #[default = 1]
    #[validate(min_value(1))]
    pub page: u32,
}

#[laravel::input]
#[validate(authenticated)]
pub struct MobileStoreCustomerInput {
    pub customer_code: Option<String>,
    #[validate(required, max_length(150))]
    pub full_name: String,
    pub nik_npwp: Option<String>,
    #[validate(required, max_length(25))]
    pub phone_whatsapp: String,
    pub email: Option<String>,
    #[validate(required)]
    pub installation_address: String,
    pub latitude: Option<Decimal>,
    pub longitude: Option<Decimal>,
    pub package_id: Option<i64>,
    pub mikrotik_router_id: Option<i64>,
    pub service_username: Option<String>,
    pub service_password: Option<String>,
    pub static_ip_address: Option<String>,
    pub billing_day: Option<i16>,
    pub isolir_day: Option<i16>,
    #[serde(default = "default_true")]
    pub auto_isolate: bool,
    #[serde(default = "default_payment_method")]
    pub payment_method: String,
}

fn default_true() -> bool {
    true
}

fn default_payment_method() -> String {
    "online".to_string()
}

fn subscription_status_slug(status: SubscriptionStatus) -> &'static str {
    match status {
        SubscriptionStatus::PendingInstallation => "pending_installation",
        SubscriptionStatus::Active => "active",
        SubscriptionStatus::Isolated => "isolated",
        SubscriptionStatus::Suspended => "suspended",
        SubscriptionStatus::Terminated => "terminated",
    }
}

#[derive(Serialize)]
struct CustomerSummaryItem {
    id: i64,
    customer_code: String,
    full_name: String,
    phone_whatsapp: String,
    email: Option<String>,
    installation_address: String,
    latitude: Option<String>,
    longitude: Option<String>,
    primary_status: Option<SubscriptionStatus>,
    primary_package: Option<String>,
    primary_router: Option<String>,
    primary_pppoe: Option<String>,
    primary_ip: Option<String>,
    primary_next_billing: Option<String>,
}

#[derive(Serialize)]
struct SelectOption {
    id: i64,
    label: String,
    extra: Option<String>,
}

pub async fn index(Query(filters): Query<MobileCustomerFilters>) -> laravel::Result<Response> {
    let search = filters.search.unwrap_or_default().trim().to_string();
    let status_filter = filters.status.unwrap_or_default().trim().to_string();

    let all_customers = Customer::query().order_by(Customer::id.desc()).get().await?;
    let packages_by_id: HashMap<i64, Package> = Package::all().await?.into_iter().map(|p| (p.id, p)).collect();
    let routers_by_id: HashMap<i64, MikrotikRouter> =
        MikrotikRouter::all().await?.into_iter().map(|r| (r.id, r)).collect();
    let subs = Subscription::query().order_by(Subscription::id.desc()).get().await?;

    let mut subs_by_customer: HashMap<i64, Vec<Subscription>> = HashMap::new();
    for s in subs {
        subs_by_customer.entry(s.customer_id).or_default().push(s);
    }

    let items: Vec<CustomerSummaryItem> = all_customers
        .into_iter()
        .filter(|c| {
            let customer_subs = subs_by_customer.get(&c.id);
            let first_sub = customer_subs.and_then(|v| v.first());

            if !status_filter.is_empty() && status_filter != "all" {
                let matches_status = match first_sub {
                    Some(sub) => subscription_status_slug(sub.status) == status_filter,
                    None => status_filter == "pending_installation",
                };
                if !matches_status {
                    return false;
                }
            }

            if !search.is_empty() {
                let q = search.to_lowercase();
                let matches_customer = c.full_name.to_lowercase().contains(&q)
                    || c.customer_code.to_lowercase().contains(&q)
                    || c.phone_whatsapp.to_lowercase().contains(&q)
                    || c.installation_address.to_lowercase().contains(&q);
                let matches_sub = customer_subs.is_some_and(|list| {
                    list.iter().any(|s| {
                        s.service_username.to_lowercase().contains(&q)
                            || s.static_ip_address
                                .as_deref()
                                .is_some_and(|ip| ip.to_lowercase().contains(&q))
                    })
                });
                if !matches_customer && !matches_sub {
                    return false;
                }
            }

            true
        })
        .map(|c| {
            let first_sub = subs_by_customer.get(&c.id).and_then(|v| v.first());
            CustomerSummaryItem {
                id: c.id,
                customer_code: c.customer_code,
                full_name: c.full_name,
                phone_whatsapp: c.phone_whatsapp,
                email: c.email,
                installation_address: c.installation_address,
                latitude: c.latitude.map(|d| d.to_string()),
                longitude: c.longitude.map(|d| d.to_string()),
                primary_status: first_sub.map(|s| s.status),
                primary_package: first_sub
                    .and_then(|s| packages_by_id.get(&s.package_id))
                    .map(|p| p.name.clone()),
                primary_router: first_sub
                    .and_then(|s| routers_by_id.get(&s.mikrotik_router_id))
                    .map(|r| r.name.clone()),
                primary_pppoe: first_sub.map(|s| s.service_username.clone()),
                primary_ip: first_sub.and_then(|s| s.static_ip_address.clone()),
                primary_next_billing: first_sub.map(|s| s.next_billing_date.to_string()),
            }
        })
        .collect();

    let total = items.len();
    let per_page: usize = 25;
    let last_page = total.div_ceil(per_page).max(1);
    let page = (filters.page as usize).clamp(1, last_page);
    let start = (page - 1) * per_page;
    let slice: Vec<CustomerSummaryItem> = items.into_iter().skip(start).take(per_page).collect();

    let package_options: Vec<SelectOption> = Package::query()
        .filter(Package::is_active.eq(true))
        .order_by(Package::price.asc())
        .get()
        .await?
        .into_iter()
        .map(|p| SelectOption {
            id: p.id,
            label: format!("{} ({} Mbps) — Rp {}", p.name, p.speed_download_mbps, p.price),
            extra: Some(p.code),
        })
        .collect();

    let router_options: Vec<SelectOption> = MikrotikRouter::query()
        .filter(MikrotikRouter::is_active.eq(true))
        .order_by(MikrotikRouter::name.asc())
        .get()
        .await?
        .into_iter()
        .map(|r| SelectOption {
            id: r.id,
            label: format!("{} ({})", r.name, r.host),
            extra: Some(r.ros_version_type),
        })
        .collect();

    Ok(Json(serde_json::json!({
        "customers": slice,
        "pagination": {
            "total": total,
            "per_page": per_page,
            "current_page": page,
            "last_page": last_page,
        },
        "packages": package_options,
        "routers": router_options,
    }))
    .into_response())
}

#[derive(Serialize)]
struct SubscriptionDetailItem {
    id: i64,
    service_username: String,
    static_ip_address: Option<String>,
    last_connected_ip: Option<String>,
    package_name: String,
    router_name: String,
    status: SubscriptionStatus,
    next_billing_date: String,
    mikrotik_sync_status: String,
}

#[derive(Serialize)]
struct CustomerInvoiceItem {
    id: i64,
    invoice_number: String,
    billing_period_start: String,
    billing_period_end: String,
    total_amount: String,
    status: InvoiceStatus,
    due_date: String,
    paid_at: Option<String>,
    smart_payment_url: String,
}

#[derive(Serialize)]
struct CustomerTicketItem {
    id: i64,
    ticket_number: String,
    subject: String,
    priority: String,
    status: String,
}

pub async fn show(customer: Customer) -> laravel::Result<Response> {
    let packages_by_id: HashMap<i64, Package> = Package::all().await?.into_iter().map(|p| (p.id, p)).collect();
    let routers_by_id: HashMap<i64, MikrotikRouter> =
        MikrotikRouter::all().await?.into_iter().map(|r| (r.id, r)).collect();

    let raw_subs = Subscription::query()
        .filter(Subscription::customer_id.eq(customer.id))
        .order_by(Subscription::id.desc())
        .get()
        .await?;

    let mut subscriptions = Vec::with_capacity(raw_subs.len());
    for s in raw_subs {
        let last_connected_ip = PppoeUsageLog::query()
            .filter(PppoeUsageLog::subscription_id.eq(s.id))
            .order_by(PppoeUsageLog::id.desc())
            .first()
            .await?
            .and_then(|log| log.address)
            .map(|ip| ip.trim().to_string())
            .filter(|ip| !ip.is_empty());

        subscriptions.push(SubscriptionDetailItem {
            id: s.id,
            service_username: s.service_username,
            static_ip_address: s.static_ip_address,
            last_connected_ip,
            package_name: packages_by_id
                .get(&s.package_id)
                .map(|p| p.name.clone())
                .unwrap_or_else(|| "-".to_string()),
            router_name: routers_by_id
                .get(&s.mikrotik_router_id)
                .map(|r| r.name.clone())
                .unwrap_or_else(|| "-".to_string()),
            status: s.status,
            next_billing_date: s.next_billing_date.to_string(),
            mikrotik_sync_status: s.mikrotik_sync_status,
        });
    }

    let app_url = laravel::config().app.url.trim_end_matches('/').to_string();
    let invoices: Vec<CustomerInvoiceItem> = Invoice::query()
        .filter(Invoice::customer_id.eq(customer.id))
        .order_by(Invoice::id.desc())
        .limit(20)
        .get()
        .await?
        .into_iter()
        .map(|i| CustomerInvoiceItem {
            id: i.id,
            invoice_number: i.invoice_number,
            billing_period_start: i.billing_period_start.to_string(),
            billing_period_end: i.billing_period_end.to_string(),
            total_amount: i.total_amount.to_string(),
            status: i.status,
            due_date: i.due_date.to_string(),
            paid_at: i.paid_at.map(|t| t.to_string()),
            smart_payment_url: format!("{app_url}/bayar/{}", i.public_token),
        })
        .collect();

    let tickets: Vec<CustomerTicketItem> = Ticket::query()
        .filter(Ticket::customer_id.eq(customer.id))
        .order_by(Ticket::id.desc())
        .limit(10)
        .get()
        .await?
        .into_iter()
        .map(|t| CustomerTicketItem {
            id: t.id,
            ticket_number: t.ticket_number,
            subject: t.subject,
            priority: t.priority,
            status: t.status,
        })
        .collect();

    Ok(Json(serde_json::json!({
        "customer": {
            "id": customer.id,
            "customer_code": customer.customer_code,
            "full_name": customer.full_name,
            "phone_whatsapp": customer.phone_whatsapp,
            "email": customer.email,
            "installation_address": customer.installation_address,
            "latitude": customer.latitude.map(|d| d.to_string()),
            "longitude": customer.longitude.map(|d| d.to_string()),
        },
        "subscriptions": subscriptions,
        "invoices": invoices,
        "tickets": tickets,
    }))
    .into_response())
}

pub async fn store(
    Authenticated(actor): Authenticated<User>,
    form: ValidRequest<MobileStoreCustomerInput>,
) -> laravel::Result<Response> {
    let ip = form.request().ip().to_string();
    let input = RegisterCustomerInput {
        customer_code: form.customer_code.clone(),
        full_name: form.full_name.clone(),
        nik_npwp: form.nik_npwp.clone(),
        phone_whatsapp: form.phone_whatsapp.clone(),
        email: form.email.clone(),
        installation_address: form.installation_address.clone(),
        latitude: form.latitude.clone(),
        longitude: form.longitude.clone(),
        portal_username: None,
        portal_password: None,
        package_id: form.package_id,
        mikrotik_router_id: form.mikrotik_router_id,
        service_username: form.service_username.clone(),
        service_password: form.service_password.clone(),
        static_ip_address: form.static_ip_address.clone(),
        isolir_profile_name: None,
        billing_day: form.billing_day,
        isolir_day: form.isolir_day,
        auto_isolate: form.auto_isolate,
        payment_method: form.payment_method.clone(),
    };

    let result = billing::register_customer(input, Some(&actor), Some(&ip)).await?;

    Ok(Json(serde_json::json!({
        "message": format!("Customer {} registered successfully.", result.customer.customer_code),
        "customer": {
            "id": result.customer.id,
            "customer_code": result.customer.customer_code,
            "full_name": result.customer.full_name,
            "phone_whatsapp": result.customer.phone_whatsapp,
        },
        "portal_username": result.portal_username,
        "wa_notification_sent": result.wa_notification_sent,
    }))
    .with_status(201))
}
