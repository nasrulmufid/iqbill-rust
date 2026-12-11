use laravel::db::seeder;
use laravel::model::{create, update};
use laravel::numeric::Decimal;
use laravel::time::Timestamp;

use crate::models::{CompanySetting, NotificationTemplate, Package, User, UserRole};

#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    company_settings().await?;
    admin_user().await?;
    packages().await?;
    notification_templates().await?;

    Ok(())
}

#[seeder(without_events)]
pub async fn company_settings() -> laravel::Result<()> {
    let company_name = std::env::var("ISP_COMPANY_NAME").unwrap_or_else(|_| "IQ Bill".into());
    let company_address = std::env::var("ISP_COMPANY_ADDRESS")
        .unwrap_or_else(|_| "Jl. Jend. Sudirman No. 1, Jakarta".into());
    let company_phone = std::env::var("ISP_COMPANY_PHONE").unwrap_or_else(|_| "6281100000001".into());
    let sumopod_environment =
        std::env::var("SUMOPOD_ENVIRONMENT").unwrap_or_else(|_| "sandbox".into());
    let sumopod_sandbox_base_url = std::env::var("SUMOPOD_SANDBOX_BASE_URL")
        .unwrap_or_else(|_| CompanySetting::DEFAULT_SUMOPOD_SANDBOX_BASE_URL.into());
    let sumopod_live_base_url = std::env::var("SUMOPOD_LIVE_BASE_URL")
        .unwrap_or_else(|_| CompanySetting::DEFAULT_SUMOPOD_LIVE_BASE_URL.into());

    if let Some(mut existing) = CompanySetting::query()
        .order_by(CompanySetting::id.asc())
        .first()
        .await?
    {
        update!(existing {
            company_name,
            company_address: Some(company_address),
            company_phone: Some(company_phone),
            sumopod_environment,
            sumopod_sandbox_base_url: Some(sumopod_sandbox_base_url),
            sumopod_live_base_url: Some(sumopod_live_base_url),
        })
        .await?;
    } else {
        create!(CompanySetting {
            company_name,
            company_address: Some(company_address),
            company_phone: Some(company_phone),
            sumopod_environment,
            sumopod_sandbox_base_url: Some(sumopod_sandbox_base_url),
            sumopod_live_base_url: Some(sumopod_live_base_url),
            sumopod_api_key_encrypted: None::<String>,
            sumopod_signing_secret_encrypted: None::<String>,
            sumopod_webhook_token_encrypted: None::<String>,
            wa_gateway_url: None::<String>,
            wa_api_token_encrypted: None::<String>,
            wa_basic_auth_user: None::<String>,
            wa_basic_auth_password_encrypted: None::<String>,
            wa_device_id: None::<String>,
            telegram_bot_token_encrypted: None::<String>,
            telegram_chat_id: None::<String>,
            google_maps_api_key_encrypted: None::<String>,
            auto_backup_passphrase_encrypted: None::<String>,
            auto_backup_telegram_chat_id: None::<String>,
            auto_backup_last_run_at: None::<Timestamp>,
            auto_backup_last_status: None::<String>,
            auto_backup_last_error: None::<String>,
        })
        .await?;
    }

    Ok(())
}

#[seeder(without_events)]
pub async fn admin_user() -> laravel::Result<()> {
    let password = std::env::var("ADMIN_PASSWORD").unwrap_or_else(|_| "password".into());
    let email = std::env::var("ADMIN_EMAIL").unwrap_or_else(|_| "admin@iqbill.local".into());
    let phone = std::env::var("ADMIN_PHONE").unwrap_or_else(|_| "6281100000000".into());

    let require_first_change = std::env::var("ADMIN_REQUIRE_PASSWORD_CHANGE")
        .map(|v| !matches!(v.to_lowercase().as_str(), "false" | "0" | "no"))
        .unwrap_or(true);

    let already_completed_initial_setup = User::query()
        .filter(User::role.eq(UserRole::SuperAdmin) & User::password_changed_at.is_not_null())
        .exists()
        .await?;

    if let Some(mut existing) = User::query()
        .filter(User::email.eq(&email))
        .first()
        .await?
    {
        update!(existing {
            name: "Super Administrator",
            phone: Some(phone),
            password: password.as_str(),
            role: UserRole::SuperAdmin,
            is_active: true,
            email_verified_at: Some(laravel::now()),
        })
        .await?;
    } else {
        create!(User {
            name: "Super Administrator",
            email: Some(email),
            username: Some("admin".to_string()),
            phone: Some(phone),
            email_verified_at: Some(laravel::now()),
            password: password.as_str(),
            role: UserRole::SuperAdmin,
            is_active: true,
            must_change_password: require_first_change && !already_completed_initial_setup,
            password_changed_at: None::<Timestamp>,
            last_login_at: None::<Timestamp>,
        })
        .await?;
    }

    Ok(())
}

#[seeder(without_events)]
pub async fn packages() -> laravel::Result<()> {
    let defaults = [
        ("HOME-20M", "Home Fiber 20 Mbps", "prof-20m", 20, 10, 150_000, Decimal::from(0)),
        ("HOME-30M", "Home Fiber 30 Mbps", "prof-30m", 30, 15, 225_000, Decimal::from(0)),
        ("BIZ-50M", "Business Fiber 50 Mbps", "prof-50m", 50, 50, 450_000, Decimal::from(11)),
    ];

    for (code, name, profile, down, up, price, tax_rate) in defaults {
        if let Some(mut existing) = Package::query()
            .filter(Package::code.eq(code))
            .first()
            .await?
        {
            update!(existing {
                name,
                mikrotik_profile_name: profile,
                speed_download_mbps: down,
                speed_upload_mbps: up,
                price: Decimal::from(price),
                tax_rate,
                is_active: true,
            })
            .await?;
        } else {
            create!(Package {
                code,
                name,
                description: None::<String>,
                service_type: "pppoe",
                mikrotik_profile_name: profile,
                speed_download_mbps: down,
                speed_upload_mbps: up,
                burst_enabled: false,
                burst_limit_download: None::<String>,
                burst_limit_upload: None::<String>,
                burst_threshold_download: None::<String>,
                burst_threshold_upload: None::<String>,
                burst_time_download: None::<i32>,
                burst_time_upload: None::<i32>,
                priority: None::<i16>,
                min_limit_download: None::<String>,
                min_limit_upload: None::<String>,
                price: Decimal::from(price),
                tax_rate,
                is_active: true,
            })
            .await?;
        }
    }

    Ok(())
}

#[seeder(without_events)]
pub async fn notification_templates() -> laravel::Result<()> {
    for item in NotificationTemplate::defaults() {
        let exists = NotificationTemplate::query()
            .filter(NotificationTemplate::key.eq(item.key))
            .exists()
            .await?;
        if !exists {
            create!(NotificationTemplate {
                key: item.key,
                label: item.label,
                body_template: item.body_template,
                is_active: true,
            })
            .await?;
        }
    }

    Ok(())
}
