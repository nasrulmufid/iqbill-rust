use std::collections::HashMap;

use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::{Timestamp, civil::Date};
use laravel::validation::invalid;
use serde::Serialize;

use crate::actions::billing;
use crate::models::{Customer, Invoice, MikrotikRouter, Package, Subscription, SubscriptionStatus};

#[laravel::query]
pub struct SubscriptionFilters {
    pub search: Option<String>,
    pub status: Option<String>,
    pub router_id: Option<String>,
    pub sort: Option<String>,
    pub dir: Option<String>,
    #[default = 1]
    #[validate(min_value(1))]
    pub page: u32,
}

#[laravel::input]
#[validate(authenticated)]
pub struct StoreSubscriptionForm {
    pub customer_id: i64,
    pub package_id: i64,
    pub mikrotik_router_id: i64,
    #[validate(required, max_length(80))]
    pub service_username: String,
    #[validate(required, max_length(120))]
    pub service_password: String,
    pub static_ip_address: Option<String>,
    pub isolir_profile_name: Option<String>,
    #[validate(min_value(1), max_value(31))]
    pub billing_day: i16,
    pub isolir_day: Option<i16>,
    #[serde(default = "default_true")]
    pub auto_isolate: bool,
    pub next_billing_date: Date,
    #[serde(default = "default_status")]
    pub status: SubscriptionStatus,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateSubscriptionForm {
    pub package_id: i64,
    pub mikrotik_router_id: i64,
    #[validate(required, max_length(80))]
    pub service_username: String,
    pub service_password: Option<String>,
    pub static_ip_address: Option<String>,
    pub isolir_profile_name: Option<String>,
    #[validate(min_value(1), max_value(31))]
    pub billing_day: i16,
    pub isolir_day: Option<i16>,
    #[serde(default = "default_true")]
    pub auto_isolate: bool,
    pub next_billing_date: Date,
    pub status: SubscriptionStatus,
}

fn default_true() -> bool {
    true
}

fn default_status() -> SubscriptionStatus {
    SubscriptionStatus::Active
}

#[derive(Serialize)]
struct SubscriptionRow {
    id: i64,
    customer_id: i64,
    customer_code: String,
    customer_name: String,
    package_id: i64,
    package_name: String,
    package_price: String,
    mikrotik_router_id: i64,
    router_name: String,
    service_username: String,
    static_ip_address: Option<String>,
    isolir_profile_name: Option<String>,
    billing_day: i16,
    isolir_day: Option<i16>,
    auto_isolate: bool,
    next_billing_date: String,
    status: SubscriptionStatus,
    mikrotik_sync_status: String,
}

#[derive(Serialize)]
struct OptionItem {
    id: i64,
    label: String,
}

pub async fn index(Query(filters): Query<SubscriptionFilters>) -> laravel::Result<Page> {
    let search = filters.search.unwrap_or_default().trim().to_string();
    let status_filter = filters.status.unwrap_or_default().trim().to_string();
    let router_filter: Option<i64> = filters
        .router_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .and_then(|s| s.parse::<i64>().ok());
    let (sort_key, sort_dir) = crate::http::handlers::parse_sort(
        filters.sort.as_deref(),
        filters.dir.as_deref(),
        &["customer", "package", "next_billing_date", "status"],
    );

    let customers: HashMap<i64, Customer> = Customer::all().await?.into_iter().map(|c| (c.id, c)).collect();
    let packages: HashMap<i64, Package> = Package::all().await?.into_iter().map(|p| (p.id, p)).collect();
    let routers: HashMap<i64, MikrotikRouter> = MikrotikRouter::all().await?.into_iter().map(|r| (r.id, r)).collect();

    let mut subs = Subscription::query().order_by(Subscription::id.desc()).get().await?;

    if !status_filter.is_empty() && status_filter != "all" {
        subs.retain(|s| {
            serde_json::to_string(&s.status)
                .map(|v| v.trim_matches('"') == status_filter)
                .unwrap_or(false)
        });
    }

    if let Some(rid) = router_filter {
        subs.retain(|s| s.mikrotik_router_id == rid);
    }

    if !search.is_empty() {
        let q = search.to_lowercase();
        subs.retain(|s| {
            let cust = customers.get(&s.customer_id);
            s.service_username.to_lowercase().contains(&q)
                || s.static_ip_address
                    .as_deref()
                    .is_some_and(|ip| ip.to_lowercase().contains(&q))
                || cust.is_some_and(|c| {
                    c.full_name.to_lowercase().contains(&q) || c.customer_code.to_lowercase().contains(&q)
                })
        });
    }

    if !sort_key.is_empty() {
        use crate::http::handlers::{apply_sort_dir, cmp_str_ci};
        subs.sort_by(|a, b| {
            let ord = match sort_key.as_str() {
                "customer" => {
                    let ca = customers
                        .get(&a.customer_id)
                        .map(|c| c.full_name.as_str())
                        .unwrap_or("");
                    let cb = customers
                        .get(&b.customer_id)
                        .map(|c| c.full_name.as_str())
                        .unwrap_or("");
                    cmp_str_ci(ca, cb).then_with(|| cmp_str_ci(&a.service_username, &b.service_username))
                }
                "package" => {
                    let pa = packages.get(&a.package_id).map(|p| p.name.as_str()).unwrap_or("");
                    let pb = packages.get(&b.package_id).map(|p| p.name.as_str()).unwrap_or("");
                    cmp_str_ci(pa, pb)
                }
                "next_billing_date" => a.next_billing_date.cmp(&b.next_billing_date),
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

    let total = subs.len();
    let per_page: usize = 20;
    let last_page = total.div_ceil(per_page).max(1);
    let page = (filters.page as usize).clamp(1, last_page);
    let start = (page - 1) * per_page;

    let rows: Vec<SubscriptionRow> = subs
        .into_iter()
        .skip(start)
        .take(per_page)
        .map(|s| {
            let cust = customers.get(&s.customer_id);
            let pkg = packages.get(&s.package_id);
            let router = routers.get(&s.mikrotik_router_id);

            SubscriptionRow {
                id: s.id,
                customer_id: s.customer_id,
                customer_code: cust.map(|c| c.customer_code.clone()).unwrap_or_default(),
                customer_name: cust.map(|c| c.full_name.clone()).unwrap_or_else(|| "-".to_string()),
                package_id: s.package_id,
                package_name: pkg.map(|p| p.name.clone()).unwrap_or_else(|| "-".to_string()),
                package_price: pkg.map(|p| p.price.to_string()).unwrap_or_default(),
                mikrotik_router_id: s.mikrotik_router_id,
                router_name: router.map(|r| r.name.clone()).unwrap_or_else(|| "-".to_string()),
                service_username: s.service_username,
                static_ip_address: s.static_ip_address,
                isolir_profile_name: s.isolir_profile_name,
                billing_day: s.billing_day,
                isolir_day: s.isolir_day,
                auto_isolate: s.auto_isolate,
                next_billing_date: s.next_billing_date.to_string(),
                status: s.status,
                mikrotik_sync_status: s.mikrotik_sync_status,
            }
        })
        .collect();

    let mut customer_opts: Vec<OptionItem> = customers
        .values()
        .map(|c| OptionItem {
            id: c.id,
            label: format!("{} — {}", c.customer_code, c.full_name),
        })
        .collect();
    customer_opts.sort_by(|a, b| a.label.cmp(&b.label));

    let mut package_opts: Vec<OptionItem> = packages
        .values()
        .filter(|p| p.is_active)
        .map(|p| OptionItem {
            id: p.id,
            label: format!("{} ({} Mbps) — Rp {}", p.name, p.speed_download_mbps, p.price),
        })
        .collect();
    package_opts.sort_by(|a, b| a.label.cmp(&b.label));

    let mut router_opts: Vec<OptionItem> = routers
        .values()
        .filter(|r| r.is_active)
        .map(|r| OptionItem {
            id: r.id,
            label: format!("{} ({})", r.name, r.host),
        })
        .collect();
    router_opts.sort_by(|a, b| a.label.cmp(&b.label));

    Ok(inertia::render(
        "Admin/Subscriptions/Index",
        props! {
            subscriptions => rows,
            pagination => serde_json::json!({
                "total": total,
                "per_page": per_page,
                "current_page": page,
                "last_page": last_page,
            }),
            filters => serde_json::json!({
                "search": search,
                "status": status_filter,
                "router_id": router_filter,
                "sort": sort_key,
                "dir": sort_dir,
            }),
            customers => customer_opts,
            packages => package_opts,
            routers => router_opts,
        },
    ))
}

pub async fn store(Valid(form): Valid<StoreSubscriptionForm>) -> laravel::Result<Redirect> {
    if Customer::find(form.customer_id).await?.is_none() {
        invalid!(customer_id => "Selected customer does not exist.");
    }
    if Package::find(form.package_id).await?.is_none() {
        invalid!(package_id => "Selected package does not exist.");
    }
    if MikrotikRouter::find(form.mikrotik_router_id).await?.is_none() {
        invalid!(mikrotik_router_id => "Selected router does not exist.");
    }

    billing::assert_router_allowed(form.package_id, form.mikrotik_router_id).await?;

    let svc_user = form.service_username.trim().to_string();
    if Subscription::query()
        .filter(Subscription::service_username.eq(&svc_user))
        .exists()
        .await?
    {
        invalid!(service_username => "PPPoE service username is already in use.");
    }

    let validated_ip = billing::assert_static_ip_available(form.static_ip_address.as_deref(), None).await?;

    let isolir_day = form.isolir_day.map(|d| d.clamp(1, 31));
    let activated_at = if form.status == SubscriptionStatus::Active {
        Some(laravel::now())
    } else {
        None
    };

    create!(Subscription {
        customer_id: form.customer_id,
        package_id: form.package_id,
        mikrotik_router_id: form.mikrotik_router_id,
        service_username: svc_user,
        service_password_encrypted: form.service_password.as_str(),
        static_ip_address: validated_ip,
        isolir_profile_name: clean_opt(form.isolir_profile_name),
        billing_day: form.billing_day,
        isolir_day,
        auto_isolate: form.auto_isolate,
        next_billing_date: form.next_billing_date,
        status: form.status,
        activated_at,
        isolated_at: None::<Timestamp>,
        mikrotik_sync_status: "pending",
        mikrotik_pending_action: Some("sync_secret".to_string()),
        mikrotik_pending_notify: false,
        mikrotik_pending_invoice_id: None::<i64>,
        mikrotik_sync_attempts: 0,
        mikrotik_last_sync_error: None::<String>,
        mikrotik_last_synced_at: None::<Timestamp>,
    })
    .await?;

    inertia::flash("toast", "Subscription created successfully.")?;
    Ok(redirect!(index))
}

pub async fn update(
    mut subscription: Subscription,
    Valid(form): Valid<UpdateSubscriptionForm>,
) -> laravel::Result<Redirect> {
    billing::assert_router_allowed(form.package_id, form.mikrotik_router_id).await?;

    let svc_user = form.service_username.trim().to_string();
    let dup = Subscription::query()
        .filter(Subscription::service_username.eq(&svc_user) & Subscription::id.ne(subscription.id))
        .exists()
        .await?;
    if dup {
        invalid!(service_username => "PPPoE service username is already in use.");
    }

    let validated_ip =
        billing::assert_static_ip_available(form.static_ip_address.as_deref(), Some(subscription.id)).await?;

    let password_update = clean_opt(form.service_password);
    let isolir_day = form.isolir_day.map(|d| d.clamp(1, 31));

    update!(subscription {
        package_id: form.package_id,
        mikrotik_router_id: form.mikrotik_router_id,
        service_username: svc_user,
        static_ip_address: validated_ip,
        isolir_profile_name: clean_opt(form.isolir_profile_name),
        billing_day: form.billing_day,
        isolir_day,
        auto_isolate: form.auto_isolate,
        next_billing_date: form.next_billing_date,
        status: form.status,
    })
    .await?;

    if let Some(pwd) = password_update {
        update!(subscription {
            service_password_encrypted: pwd.as_str(),
        })
        .await?;
    }

    inertia::flash("toast", "Subscription updated successfully.")?;
    Ok(redirect!(index))
}

pub async fn destroy(subscription: Subscription) -> laravel::Result<Redirect> {
    let has_invoices = Invoice::query()
        .filter(Invoice::subscription_id.eq(subscription.id))
        .exists()
        .await?;

    if has_invoices {
        inertia::flash("error", "Cannot delete subscription because it already has invoices.")?;
        return Ok(redirect!(index));
    }

    subscription.delete().await?;
    inertia::flash("toast", "Subscription deleted successfully.")?;
    Ok(redirect!(index))
}

fn clean_opt(value: Option<String>) -> Option<String> {
    value.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}
