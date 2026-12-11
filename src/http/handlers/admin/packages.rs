use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;

use crate::models::{MikrotikRouter, Package, Subscription};

#[laravel::input]
#[validate(authenticated)]
pub struct PackageForm {
    #[validate(required, max_length(30))]
    pub code: String,
    #[validate(required, max_length(100))]
    pub name: String,
    pub description: Option<String>,
    #[validate(required, max_length(80))]
    pub mikrotik_profile_name: String,
    #[validate(min_value(1), max_value(10000))]
    pub speed_download_mbps: i32,
    #[validate(min_value(1), max_value(10000))]
    pub speed_upload_mbps: i32,
    #[serde(default)]
    pub burst_enabled: bool,
    pub burst_limit_download: Option<String>,
    pub burst_limit_upload: Option<String>,
    pub burst_threshold_download: Option<String>,
    pub burst_threshold_upload: Option<String>,
    pub burst_time_download: Option<i32>,
    pub burst_time_upload: Option<i32>,
    pub priority: Option<i16>,
    pub min_limit_download: Option<String>,
    pub min_limit_upload: Option<String>,
    pub price: Decimal,
    #[serde(default = "default_tax_rate")]
    pub tax_rate: Decimal,
    #[serde(default = "default_active")]
    pub is_active: bool,
    #[serde(default)]
    pub router_ids: Vec<i64>,
}

fn default_tax_rate() -> Decimal {
    Decimal::from(0)
}

fn default_active() -> bool {
    true
}

#[derive(Serialize)]
struct PackageRow {
    id: i64,
    code: String,
    name: String,
    description: Option<String>,
    service_type: String,
    mikrotik_profile_name: String,
    speed_download_mbps: i32,
    speed_upload_mbps: i32,
    burst_enabled: bool,
    burst_limit_download: Option<String>,
    burst_limit_upload: Option<String>,
    burst_threshold_download: Option<String>,
    burst_threshold_upload: Option<String>,
    burst_time_download: Option<i32>,
    burst_time_upload: Option<i32>,
    priority: Option<i16>,
    min_limit_download: Option<String>,
    min_limit_upload: Option<String>,
    mikrotik_rate_limit: String,
    price: String,
    tax_rate: String,
    is_active: bool,
    router_ids: Vec<i64>,
    subscriptions_count: u64,
}

#[derive(Serialize)]
struct RouterOption {
    id: i64,
    name: String,
    host: String,
    is_active: bool,
}

pub async fn index() -> laravel::Result<Page> {
    let packages = Package::query()
        .order_by(Package::id.desc())
        .get()
        .await?;

    let routers = MikrotikRouter::query()
        .order_by(MikrotikRouter::name.asc())
        .get()
        .await?;

    let mut rows = Vec::with_capacity(packages.len());
    for pkg in packages {
        let router_ids: Vec<i64> = db::table("mikrotik_router_package")
            .select(["mikrotik_router_id"])
            .filter(db::col("package_id").eq(pkg.id))
            .get::<(i64,)>()
            .await?
            .into_iter()
            .map(|(id,)| id)
            .collect();

        let subscriptions_count = Subscription::query()
            .filter(Subscription::package_id.eq(pkg.id))
            .count()
            .await?;

        let rate_limit = pkg.mikrotik_rate_limit();

        rows.push(PackageRow {
            id: pkg.id,
            code: pkg.code,
            name: pkg.name,
            description: pkg.description,
            service_type: pkg.service_type,
            mikrotik_profile_name: pkg.mikrotik_profile_name,
            speed_download_mbps: pkg.speed_download_mbps,
            speed_upload_mbps: pkg.speed_upload_mbps,
            burst_enabled: pkg.burst_enabled,
            burst_limit_download: pkg.burst_limit_download,
            burst_limit_upload: pkg.burst_limit_upload,
            burst_threshold_download: pkg.burst_threshold_download,
            burst_threshold_upload: pkg.burst_threshold_upload,
            burst_time_download: pkg.burst_time_download,
            burst_time_upload: pkg.burst_time_upload,
            priority: pkg.priority,
            min_limit_download: pkg.min_limit_download,
            min_limit_upload: pkg.min_limit_upload,
            mikrotik_rate_limit: rate_limit,
            price: pkg.price.to_string(),
            tax_rate: pkg.tax_rate.to_string(),
            is_active: pkg.is_active,
            router_ids,
            subscriptions_count,
        });
    }

    let router_options: Vec<RouterOption> = routers
        .into_iter()
        .map(|r| RouterOption {
            id: r.id,
            name: r.name,
            host: r.host,
            is_active: r.is_active,
        })
        .collect();

    Ok(inertia::render(
        "Admin/Packages/Index",
        props! { packages => rows, routers => router_options },
    ))
}

pub async fn store(Valid(form): Valid<PackageForm>) -> laravel::Result<Redirect> {
    let code = form.code.trim().to_uppercase();
    if Package::query().filter(Package::code.eq(&code)).exists().await? {
        invalid!(code => "Package code is already taken.");
    }

    validate_burst(&form)?;

    let pkg = create!(Package {
        code,
        name: form.name.trim(),
        description: clean_opt(form.description),
        service_type: "pppoe",
        mikrotik_profile_name: form.mikrotik_profile_name.trim(),
        speed_download_mbps: form.speed_download_mbps,
        speed_upload_mbps: form.speed_upload_mbps,
        burst_enabled: form.burst_enabled,
        burst_limit_download: clean_opt(form.burst_limit_download),
        burst_limit_upload: clean_opt(form.burst_limit_upload),
        burst_threshold_download: clean_opt(form.burst_threshold_download),
        burst_threshold_upload: clean_opt(form.burst_threshold_upload),
        burst_time_download: form.burst_time_download,
        burst_time_upload: form.burst_time_upload,
        priority: form.priority,
        min_limit_download: clean_opt(form.min_limit_download),
        min_limit_upload: clean_opt(form.min_limit_upload),
        price: form.price,
        tax_rate: form.tax_rate,
        is_active: form.is_active,
    })
    .await?;

    sync_package_routers(pkg.id, &form.router_ids).await?;

    inertia::flash("toast", "Package created successfully.")?;
    Ok(redirect!(index))
}

pub async fn update(
    mut package: Package,
    Valid(form): Valid<PackageForm>,
) -> laravel::Result<Redirect> {
    let code = form.code.trim().to_uppercase();
    let duplicate = Package::query()
        .filter(Package::code.eq(&code) & Package::id.ne(package.id))
        .exists()
        .await?;
    if duplicate {
        invalid!(code => "Package code is already taken.");
    }

    validate_burst(&form)?;

    update!(package {
        code,
        name: form.name.trim(),
        description: clean_opt(form.description),
        mikrotik_profile_name: form.mikrotik_profile_name.trim(),
        speed_download_mbps: form.speed_download_mbps,
        speed_upload_mbps: form.speed_upload_mbps,
        burst_enabled: form.burst_enabled,
        burst_limit_download: clean_opt(form.burst_limit_download),
        burst_limit_upload: clean_opt(form.burst_limit_upload),
        burst_threshold_download: clean_opt(form.burst_threshold_download),
        burst_threshold_upload: clean_opt(form.burst_threshold_upload),
        burst_time_download: form.burst_time_download,
        burst_time_upload: form.burst_time_upload,
        priority: form.priority,
        min_limit_download: clean_opt(form.min_limit_download),
        min_limit_upload: clean_opt(form.min_limit_upload),
        price: form.price,
        tax_rate: form.tax_rate,
        is_active: form.is_active,
    })
    .await?;

    sync_package_routers(package.id, &form.router_ids).await?;

    inertia::flash("toast", "Package updated successfully.")?;
    Ok(redirect!(index))
}

pub async fn destroy(package: Package) -> laravel::Result<Redirect> {
    let in_use = Subscription::query()
        .filter(Subscription::package_id.eq(package.id))
        .exists()
        .await?;

    if in_use {
        inertia::flash(
            "error",
            "Cannot delete package because it is still used by active or existing subscriptions.",
        )?;
        return Ok(redirect!(index));
    }

    package.delete().await?;
    inertia::flash("toast", "Package deleted successfully.")?;
    Ok(redirect!(index))
}

fn validate_burst(form: &PackageForm) -> laravel::Result<()> {
    if !form.burst_enabled {
        return Ok(());
    }

    if form.burst_limit_download.as_deref().unwrap_or("").trim().is_empty()
        || form.burst_limit_upload.as_deref().unwrap_or("").trim().is_empty()
        || form.burst_threshold_download.as_deref().unwrap_or("").trim().is_empty()
        || form.burst_threshold_upload.as_deref().unwrap_or("").trim().is_empty()
        || form.burst_time_download.is_none()
        || form.burst_time_upload.is_none()
    {
        invalid!(burst_enabled => "Burst limit, threshold, and burst time are required when burst is enabled.");
    }

    Ok(())
}

async fn sync_package_routers(package_id: i64, router_ids: &[i64]) -> laravel::Result<()> {
    db::table("mikrotik_router_package")
        .filter(db::col("package_id").eq(package_id))
        .delete()
        .await?;

    let mut unique: Vec<i64> = router_ids.to_vec();
    unique.sort_unstable();
    unique.dedup();

    let now = laravel::now().timestamp();
    for router_id in unique {
        if MikrotikRouter::find(router_id).await?.is_some() {
            db::table("mikrotik_router_package")
                .insert(db::values! {
                    mikrotik_router_id: router_id,
                    package_id: package_id,
                    created_at: now,
                    updated_at: now,
                })
                .await?;
        }
    }

    Ok(())
}

fn clean_opt(value: Option<String>) -> Option<String> {
    value
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}
