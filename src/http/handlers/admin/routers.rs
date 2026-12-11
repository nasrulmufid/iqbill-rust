use std::collections::HashMap;
use std::net::IpAddr;

use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde::Serialize;

use crate::models::{Customer, MikrotikBackup, MikrotikRouter, Subscription};

fn is_valid_router_host(host: &str) -> bool {
    let h = host.trim().to_lowercase();
    if h.is_empty()
        || h == "localhost"
        || h.ends_with(".localhost")
        || h.contains("://")
        || h.contains('/')
        || h.contains(' ')
    {
        return false;
    }
    if let Ok(ip) = h.parse::<IpAddr>() {
        return match ip {
            IpAddr::V4(v4) => {
                !v4.is_loopback()
                    && !v4.is_unspecified()
                    && !v4.is_link_local()
                    && !v4.is_broadcast()
            }
            IpAddr::V6(v6) => !v6.is_loopback() && !v6.is_unspecified(),
        };
    }
    true
}

#[laravel::input]
#[validate(authenticated)]
pub struct StoreRouterForm {
    #[validate(required, max_length(100))]
    pub name: String,
    #[validate(required, one_of("v6", "v7"))]
    pub ros_version_type: String,
    #[validate(required, max_length(120))]
    pub host: String,
    #[validate(min_value(1), max_value(65535))]
    pub api_port: i32,
    #[validate(min_value(1), max_value(65535))]
    pub rest_port: i32,
    #[validate(min_value(1), max_value(65535))]
    pub ssh_port: i32,
    #[serde(default)]
    pub use_ssl: bool,
    #[validate(required, max_length(80))]
    pub username: String,
    #[validate(required, max_length(120))]
    pub password: String,
    #[validate(required, max_length(80))]
    pub isolir_address_list: String,
    pub isolir_profile_name: Option<String>,
    #[serde(default = "default_true")]
    pub is_active: bool,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateRouterForm {
    #[validate(required, max_length(100))]
    pub name: String,
    #[validate(required, one_of("v6", "v7"))]
    pub ros_version_type: String,
    #[validate(required, max_length(120))]
    pub host: String,
    #[validate(min_value(1), max_value(65535))]
    pub api_port: i32,
    #[validate(min_value(1), max_value(65535))]
    pub rest_port: i32,
    #[validate(min_value(1), max_value(65535))]
    pub ssh_port: i32,
    #[serde(default)]
    pub use_ssl: bool,
    #[validate(required, max_length(80))]
    pub username: String,
    pub password: Option<String>,
    #[validate(required, max_length(80))]
    pub isolir_address_list: String,
    pub isolir_profile_name: Option<String>,
    #[serde(default = "default_true")]
    pub is_active: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Serialize)]
struct RouterRow {
    id: i64,
    name: String,
    ros_version_type: String,
    host: String,
    api_port: i32,
    rest_port: i32,
    ssh_port: i32,
    use_ssl: bool,
    username: String,
    isolir_address_list: String,
    isolir_profile_name: Option<String>,
    is_active: bool,
    is_reachable: bool,
    ros_version: Option<String>,
    last_health_error: Option<String>,
    subscriptions_count: u64,
    pending_sync_count: u64,
}

#[derive(Serialize)]
struct PendingSubscriptionRow {
    id: i64,
    customer_id: i64,
    customer_name: String,
    service_username: String,
    router_id: i64,
    router_name: String,
    sync_status: String,
    pending_action: Option<String>,
    last_error: Option<String>,
}

pub async fn index() -> laravel::Result<Page> {
    let routers = MikrotikRouter::query()
        .order_by(MikrotikRouter::id.desc())
        .get()
        .await?;

    let router_names: HashMap<i64, String> = routers
        .iter()
        .map(|r| (r.id, r.name.clone()))
        .collect();
    let customers: HashMap<i64, String> = Customer::all()
        .await?
        .into_iter()
        .map(|c| (c.id, c.full_name))
        .collect();

    let all_subs = Subscription::all().await?;
    let mut subs_count_map: HashMap<i64, u64> = HashMap::new();
    let mut pending_count_map: HashMap<i64, u64> = HashMap::new();
    let mut pending_subscriptions = Vec::new();

    for s in all_subs {
        *subs_count_map.entry(s.mikrotik_router_id).or_insert(0) += 1;
        if s.mikrotik_sync_status == "pending" || s.mikrotik_sync_status == "failed" {
            *pending_count_map.entry(s.mikrotik_router_id).or_insert(0) += 1;
            pending_subscriptions.push(PendingSubscriptionRow {
                id: s.id,
                customer_id: s.customer_id,
                customer_name: customers
                    .get(&s.customer_id)
                    .cloned()
                    .unwrap_or_else(|| "-".to_string()),
                service_username: s.service_username,
                router_id: s.mikrotik_router_id,
                router_name: router_names
                    .get(&s.mikrotik_router_id)
                    .cloned()
                    .unwrap_or_else(|| "-".to_string()),
                sync_status: s.mikrotik_sync_status,
                pending_action: s.mikrotik_pending_action,
                last_error: s.mikrotik_last_sync_error,
            });
        }
    }

    let rows: Vec<RouterRow> = routers
        .into_iter()
        .map(|r| {
            let subscriptions_count = subs_count_map.get(&r.id).copied().unwrap_or(0);
            let pending_sync_count = pending_count_map.get(&r.id).copied().unwrap_or(0);
            RouterRow {
                id: r.id,
                name: r.name,
                ros_version_type: r.ros_version_type,
                host: r.host,
                api_port: r.api_port,
                rest_port: r.rest_port,
                ssh_port: r.ssh_port,
                use_ssl: r.use_ssl,
                username: r.username,
                isolir_address_list: r.isolir_address_list,
                isolir_profile_name: r.isolir_profile_name,
                is_active: r.is_active,
                is_reachable: r.is_reachable,
                ros_version: r.ros_version,
                last_health_error: r.last_health_error,
                subscriptions_count,
                pending_sync_count,
            }
        })
        .collect();

    Ok(inertia::render(
        "Admin/Routers/Index",
        props! {
            routers => rows,
            pending_subscriptions,
        },
    ))
}

pub async fn store(Valid(form): Valid<StoreRouterForm>) -> laravel::Result<Redirect> {
    if !is_valid_router_host(&form.host) {
        invalid!(host => "Invalid or disallowed router host (loopback/link-local addresses are blocked).");
    }
    if form.password.trim().is_empty() {
        invalid!(password => "Router password is required.");
    }

    create!(MikrotikRouter {
        name: form.name.trim(),
        ros_version_type: form.ros_version_type.trim(),
        host: form.host.trim(),
        api_port: form.api_port,
        rest_port: form.rest_port,
        ssh_port: form.ssh_port,
        use_ssl: form.use_ssl,
        username: form.username.trim(),
        password_encrypted: form.password.as_str(),
        isolir_address_list: form.isolir_address_list.trim(),
        isolir_profile_name: clean_opt(form.isolir_profile_name),
        is_active: form.is_active,
        is_reachable: true,
        last_health_check_at: None::<Timestamp>,
        last_health_error: None::<String>,
        ros_version: None::<String>,
        default_firewall_installed_at: None::<Timestamp>,
    })
    .await?;

    inertia::flash("toast", "MikroTik router added successfully.")?;
    Ok(redirect!(index))
}

pub async fn update(
    mut router: MikrotikRouter,
    Valid(form): Valid<UpdateRouterForm>,
) -> laravel::Result<Redirect> {
    if !is_valid_router_host(&form.host) {
        invalid!(host => "Invalid or disallowed router host (loopback/link-local addresses are blocked).");
    }
    let password_update = clean_opt(form.password);

    update!(router {
        name: form.name.trim(),
        ros_version_type: form.ros_version_type.trim(),
        host: form.host.trim(),
        api_port: form.api_port,
        rest_port: form.rest_port,
        ssh_port: form.ssh_port,
        use_ssl: form.use_ssl,
        username: form.username.trim(),
        isolir_address_list: form.isolir_address_list.trim(),
        isolir_profile_name: clean_opt(form.isolir_profile_name),
        is_active: form.is_active,
    })
    .await?;

    if let Some(new_password) = password_update {
        update!(router {
            password_encrypted: new_password.as_str(),
        })
        .await?;
    }

    inertia::flash("toast", "MikroTik router updated successfully.")?;
    Ok(redirect!(index))
}

pub async fn destroy(router: MikrotikRouter) -> laravel::Result<Redirect> {
    let in_use = Subscription::query()
        .filter(Subscription::mikrotik_router_id.eq(router.id))
        .exists()
        .await?;

    if in_use {
        inertia::flash(
            "error",
            "Cannot delete router because it still has active or existing subscriptions.",
        )?;
        return Ok(redirect!(index));
    }

    let router_backups = MikrotikBackup::query()
        .filter(MikrotikBackup::mikrotik_router_id.eq(router.id))
        .get()
        .await?;
    for b in router_backups {
        let _ = tokio::fs::remove_file(&b.file_path).await;
    }

    router.delete().await?;
    inertia::flash("toast", "MikroTik router deleted successfully.")?;
    Ok(redirect!(index))
}

fn clean_opt(value: Option<String>) -> Option<String> {
    value
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}
