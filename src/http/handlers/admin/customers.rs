use std::collections::HashMap;

use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};
use serde::Serialize;

use crate::actions::billing::{self, RegisterCustomerInput};
use crate::models::{
    AuditLog, Customer, Invoice, InvoiceStatus, MikrotikRouter, Package, PppoeUsageLog, Subscription,
    SubscriptionStatus, Ticket, User,
};

#[laravel::query]
pub struct CustomerFilters {
    pub search: Option<String>,
    pub status: Option<String>,
    pub package_id: Option<String>,
    pub sort: Option<String>,
    pub dir: Option<String>,
    #[default = 1]
    #[validate(min_value(1))]
    pub page: u32,
}

#[laravel::input]
#[validate(authenticated)]
pub struct StoreCustomerForm {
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
    pub portal_username: Option<String>,
    pub portal_password: Option<String>,
    pub package_id: Option<i64>,
    pub mikrotik_router_id: Option<i64>,
    pub service_username: Option<String>,
    pub service_password: Option<String>,
    pub static_ip_address: Option<String>,
    pub isolir_profile_name: Option<String>,
    pub billing_day: Option<i16>,
    pub isolir_day: Option<i16>,
    #[serde(default = "default_true")]
    pub auto_isolate: bool,
    #[serde(default = "default_payment_method")]
    pub payment_method: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateCustomerForm {
    #[validate(required, max_length(30))]
    pub customer_code: String,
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
}

fn default_true() -> bool {
    true
}

fn default_payment_method() -> String {
    "online".to_string()
}

#[derive(Serialize)]
struct CustomerListItem {
    id: i64,
    customer_code: String,
    full_name: String,
    phone_whatsapp: String,
    email: Option<String>,
    installation_address: String,
    portal_username: Option<String>,
    subscriptions_count: usize,
    primary_status: Option<SubscriptionStatus>,
    primary_package: Option<String>,
    primary_next_billing: Option<String>,
}

#[derive(Serialize)]
struct SelectOption {
    id: i64,
    label: String,
    extra: Option<String>,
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

pub async fn index(Query(filters): Query<CustomerFilters>) -> laravel::Result<Page> {
    let search = filters.search.unwrap_or_default().trim().to_string();
    let status_filter = filters.status.unwrap_or_default().trim().to_string();
    let package_filter: Option<i64> = filters
        .package_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .and_then(|s| s.parse::<i64>().ok());
    let (sort_key, sort_dir) = crate::http::handlers::parse_sort(
        filters.sort.as_deref(),
        filters.dir.as_deref(),
        &["name", "contact", "package", "status", "active_until"],
    );

    let all_customers = Customer::query().order_by(Customer::id.desc()).get().await?;

    let users_by_id: HashMap<i64, User> = User::all().await?.into_iter().map(|u| (u.id, u)).collect();
    let packages_by_id: HashMap<i64, Package> = Package::all().await?.into_iter().map(|p| (p.id, p)).collect();
    let subs = Subscription::query().order_by(Subscription::id.desc()).get().await?;

    let mut subs_by_customer: HashMap<i64, Vec<Subscription>> = HashMap::new();
    for s in subs {
        subs_by_customer.entry(s.customer_id).or_default().push(s);
    }

    let mut items: Vec<(CustomerListItem, Option<i64>)> = all_customers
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

            if let Some(pid) = package_filter {
                let has_pkg = customer_subs.is_some_and(|list| list.iter().any(|s| s.package_id == pid));
                if !has_pkg {
                    return false;
                }
            }

            if !search.is_empty() {
                let q = search.to_lowercase();
                let matches_customer = c.full_name.to_lowercase().contains(&q)
                    || c.customer_code.to_lowercase().contains(&q)
                    || c.phone_whatsapp.to_lowercase().contains(&q)
                    || c.email.as_deref().is_some_and(|e| e.to_lowercase().contains(&q))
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
            let portal_username = c
                .user_id
                .and_then(|uid| users_by_id.get(&uid))
                .and_then(|u| u.username.clone());
            let customer_subs = subs_by_customer.get(&c.id);
            let first_sub = customer_subs.and_then(|v| v.first());

            (
                CustomerListItem {
                    id: c.id,
                    customer_code: c.customer_code,
                    full_name: c.full_name,
                    phone_whatsapp: c.phone_whatsapp,
                    email: c.email,
                    installation_address: c.installation_address,
                    portal_username,
                    subscriptions_count: customer_subs.map_or(0, Vec::len),
                    primary_status: first_sub.map(|s| s.status),
                    primary_package: first_sub
                        .and_then(|s| packages_by_id.get(&s.package_id))
                        .map(|p| p.name.clone()),
                    primary_next_billing: first_sub.map(|s| s.next_billing_date.to_string()),
                },
                first_sub.map(|s| s.package_id),
            )
        })
        .collect();

    if !sort_key.is_empty() {
        use crate::http::handlers::{apply_sort_dir, cmp_str_ci};
        items.sort_by(|(a, _), (b, _)| {
            let ord = match sort_key.as_str() {
                "name" => {
                    cmp_str_ci(&a.full_name, &b.full_name).then_with(|| cmp_str_ci(&a.customer_code, &b.customer_code))
                }
                "contact" => cmp_str_ci(&a.phone_whatsapp, &b.phone_whatsapp),
                "package" => cmp_str_ci(
                    a.primary_package.as_deref().unwrap_or(""),
                    b.primary_package.as_deref().unwrap_or(""),
                ),
                "status" => {
                    let sa = a
                        .primary_status
                        .map(subscription_status_slug)
                        .unwrap_or("pending_installation");
                    let sb = b
                        .primary_status
                        .map(subscription_status_slug)
                        .unwrap_or("pending_installation");
                    sa.cmp(sb)
                }
                "active_until" => a
                    .primary_next_billing
                    .as_deref()
                    .unwrap_or("")
                    .cmp(b.primary_next_billing.as_deref().unwrap_or("")),
                _ => std::cmp::Ordering::Equal,
            };
            apply_sort_dir(ord, &sort_dir).then_with(|| b.id.cmp(&a.id))
        });
    }

    let total = items.len();
    let per_page: usize = 20;
    let current_page = (filters.page as usize).max(1);
    let last_page = total.div_ceil(per_page).max(1);
    let page = current_page.min(last_page);
    let start = (page - 1) * per_page;
    let slice: Vec<CustomerListItem> = items
        .into_iter()
        .skip(start)
        .take(per_page)
        .map(|(item, _)| item)
        .collect();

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

    Ok(inertia::render(
        "Admin/Customers/Index",
        props! {
            customers => slice,
            pagination => serde_json::json!({
                "total": total,
                "per_page": per_page,
                "current_page": page,
                "last_page": last_page,
            }),
            search => search,
            status => status_filter,
            package_id => package_filter.map(|id| id.to_string()).unwrap_or_default(),
            sort => sort_key,
            dir => sort_dir,
            packages => package_options,
            routers => router_options,
        },
    ))
}

#[derive(Serialize)]
struct CustomerSubscriptionItem {
    id: i64,
    service_username: String,
    static_ip_address: Option<String>,
    last_connected_ip: Option<String>,
    package_name: String,
    router_name: String,
    status: SubscriptionStatus,
    billing_day: i16,
    isolir_day: Option<i16>,
    auto_isolate: bool,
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
}

#[derive(Serialize)]
struct CustomerTicketItem {
    id: i64,
    ticket_number: String,
    subject: String,
    category: String,
    priority: String,
    status: String,
}

#[derive(Serialize)]
struct PortalUserInfo {
    id: i64,
    username: Option<String>,
    email: Option<String>,
    is_active: bool,
}

pub async fn show(customer: Customer) -> laravel::Result<Page> {
    let portal_user = match customer.user_id {
        Some(uid) => User::find(uid).await?.map(|u| PortalUserInfo {
            id: u.id,
            username: u.username,
            email: u.email,
            is_active: u.is_active,
        }),
        None => None,
    };

    let packages_by_id: HashMap<i64, Package> = Package::all().await?.into_iter().map(|p| (p.id, p)).collect();
    let routers_by_id: HashMap<i64, MikrotikRouter> =
        MikrotikRouter::all().await?.into_iter().map(|r| (r.id, r)).collect();

    let raw_subscriptions = Subscription::query()
        .filter(Subscription::customer_id.eq(customer.id))
        .order_by(Subscription::id.desc())
        .get()
        .await?;

    let mut subscriptions = Vec::with_capacity(raw_subscriptions.len());
    for s in raw_subscriptions {
        let last_connected_ip = PppoeUsageLog::query()
            .filter(PppoeUsageLog::subscription_id.eq(s.id))
            .order_by(PppoeUsageLog::id.desc())
            .first()
            .await?
            .and_then(|log| log.address)
            .map(|ip| ip.trim().to_string())
            .filter(|ip| !ip.is_empty());

        subscriptions.push(CustomerSubscriptionItem {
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
            billing_day: s.billing_day,
            isolir_day: s.isolir_day,
            auto_isolate: s.auto_isolate,
            next_billing_date: s.next_billing_date.to_string(),
            mikrotik_sync_status: s.mikrotik_sync_status,
        });
    }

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
            category: t.category,
            priority: t.priority,
            status: t.status,
        })
        .collect();

    let sub_ids: Vec<i64> = subscriptions.iter().map(|s| s.id).collect();
    let recent_audits: Vec<AuditLog> = AuditLog::query()
        .order_by(AuditLog::id.desc())
        .limit(50)
        .get()
        .await?
        .into_iter()
        .filter(|a| {
            (a.auditable_type == "Customer" && a.auditable_id == customer.id)
                || (a.auditable_type == "Subscription" && sub_ids.contains(&a.auditable_id))
        })
        .take(15)
        .collect();

    Ok(inertia::render(
        "Admin/Customers/Show",
        props! {
            customer,
            portal_user,
            subscriptions,
            invoices,
            tickets,
            recent_audits,
        },
    ))
}

pub async fn store(
    Authenticated(actor): Authenticated<User>,
    form: ValidRequest<StoreCustomerForm>,
) -> laravel::Result<Redirect> {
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
        portal_username: form.portal_username.clone(),
        portal_password: form.portal_password.clone(),
        package_id: form.package_id,
        mikrotik_router_id: form.mikrotik_router_id,
        service_username: form.service_username.clone(),
        service_password: form.service_password.clone(),
        static_ip_address: form.static_ip_address.clone(),
        isolir_profile_name: form.isolir_profile_name.clone(),
        billing_day: form.billing_day,
        isolir_day: form.isolir_day,
        auto_isolate: form.auto_isolate,
        payment_method: form.payment_method.clone(),
    };

    let result = billing::register_customer(input, Some(&actor), Some(&ip)).await?;

    let wa_suffix = match result.wa_notification_sent {
        Some(true) => " QRIS payment link sent via WhatsApp.",
        Some(false) => " (WhatsApp delivery failed — check Go-WhatsApp Device connection.)",
        None => "",
    };

    inertia::flash(
        "toast",
        format!(
            "Customer {} registered (Portal username: {}).{}",
            result.customer.customer_code, result.portal_username, wa_suffix
        ),
    )?;

    Ok(redirect!(show, &result.customer))
}

pub async fn update(mut customer: Customer, Valid(form): Valid<UpdateCustomerForm>) -> laravel::Result<Redirect> {
    let code = form.customer_code.trim().to_string();
    let duplicate = Customer::query()
        .filter(Customer::customer_code.eq(&code) & Customer::id.ne(customer.id))
        .exists()
        .await?;
    if duplicate {
        invalid!(customer_code => "Customer code is already taken.");
    }

    let normalized = billing::normalize_whatsapp_phone(&form.phone_whatsapp);
    let phone_whatsapp = if normalized.is_empty() {
        form.phone_whatsapp.trim().to_string()
    } else {
        normalized
    };

    let next_lat = form.latitude.clone().or(customer.latitude.clone());
    let next_lng = form.longitude.clone().or(customer.longitude.clone());

    update!(customer {
        customer_code: code,
        full_name: form.full_name.trim(),
        nik_npwp: clean_opt(form.nik_npwp),
        phone_whatsapp,
        email: clean_opt(form.email).map(|e| e.to_lowercase()),
        installation_address: form.installation_address.trim(),
        latitude: next_lat,
        longitude: next_lng,
    })
    .await?;

    inertia::flash("toast", "Customer profile updated successfully.")?;
    Ok(redirect!(show, &customer))
}

pub async fn destroy(customer: Customer) -> laravel::Result<Redirect> {
    let has_invoices = Invoice::query()
        .filter(Invoice::customer_id.eq(customer.id))
        .exists()
        .await?;

    if has_invoices {
        inertia::flash("error", "Cannot delete customer with existing invoices.")?;
        return Ok(redirect!(index));
    }

    let user_id = customer.user_id;
    customer.delete().await?;

    if let Some(uid) = user_id
        && let Some(user) = User::find(uid).await?
        && !user.role.is_staff()
    {
        let _ = user.delete().await;
    }

    inertia::flash("toast", "Customer deleted successfully.")?;
    Ok(redirect!(index))
}

fn clean_opt(value: Option<String>) -> Option<String> {
    value.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}
