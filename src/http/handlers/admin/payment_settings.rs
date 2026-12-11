use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;

use crate::models::CompanySetting;
use crate::services::{sumopod, telegram};

#[laravel::input]
#[validate(authenticated)]
pub struct UpdatePaymentSettingsForm {
    #[validate(required, max_length(150))]
    pub company_name: String,
    pub company_address: Option<String>,
    pub company_phone: Option<String>,
    #[validate(required, max_length(15))]
    pub invoice_prefix: String,
    #[validate(required, max_length(15))]
    pub payment_prefix: String,
    #[validate(min_value(1), max_value(60))]
    pub default_due_days: i16,
    #[validate(min_value(0), max_value(30))]
    pub grace_period_days: i16,
    #[serde(default)]
    pub pregenerate_qris_on_invoice: bool,
    #[serde(default)]
    pub usage_tracking_enabled: bool,

    #[validate(required, one_of("sandbox", "live"))]
    pub sumopod_environment: String,
    pub sumopod_sandbox_base_url: Option<String>,
    pub sumopod_live_base_url: Option<String>,
    pub sumopod_api_key: Option<String>,
    #[validate(required, one_of("signature", "token", "auto"))]
    pub sumopod_webhook_verification_mode: String,
    pub sumopod_signing_secret: Option<String>,
    pub sumopod_webhook_token: Option<String>,
    #[validate(required, one_of("merchant", "customer"))]
    pub sumopod_fee_bearer: String,

    pub wa_gateway_url: Option<String>,
    pub wa_api_token: Option<String>,
    pub wa_basic_auth_user: Option<String>,
    pub wa_basic_auth_password: Option<String>,
    pub wa_device_id: Option<String>,

    #[serde(default)]
    pub telegram_enabled: bool,
    pub telegram_bot_token: Option<String>,
    pub telegram_chat_id: Option<String>,
    #[serde(default)]
    pub telegram_notify_payment: bool,
    #[serde(default)]
    pub telegram_notify_error: bool,

    pub google_maps_api_key: Option<String>,
}

pub async fn edit() -> laravel::Result<Page> {
    let s = CompanySetting::current().await?;

    Ok(inertia::render(
        "Admin/Settings/Payment",
        props! {
            settings => serde_json::json!({
                "company_name": s.company_name,
                "company_address": s.company_address,
                "company_phone": s.company_phone,
                "invoice_prefix": s.invoice_prefix,
                "payment_prefix": s.payment_prefix,
                "default_due_days": s.default_due_days,
                "grace_period_days": s.grace_period_days,
                "pregenerate_qris_on_invoice": s.pregenerate_qris_on_invoice,
                "usage_tracking_enabled": s.usage_tracking_enabled,
                "sumopod_environment": s.sumopod_environment,
                "sumopod_sandbox_base_url": s.sumopod_sandbox_base_url,
                "sumopod_live_base_url": s.sumopod_live_base_url,
                "sumopod_webhook_verification_mode": s.sumopod_webhook_verification_mode,
                "sumopod_fee_bearer": s.sumopod_fee_bearer,
                "has_sumopod_api_key": s.sumopod_api_key_encrypted.is_some(),
                "has_sumopod_signing_secret": s.sumopod_signing_secret_encrypted.is_some(),
                "has_sumopod_webhook_token": s.sumopod_webhook_token_encrypted.is_some(),
                "wa_gateway_url": s.wa_gateway_url,
                "wa_basic_auth_user": s.wa_basic_auth_user,
                "wa_device_id": s.wa_device_id,
                "has_wa_api_token": s.wa_api_token_encrypted.is_some(),
                "has_wa_basic_auth_password": s.wa_basic_auth_password_encrypted.is_some(),
                "telegram_enabled": s.telegram_enabled,
                "telegram_chat_id": s.telegram_chat_id,
                "telegram_notify_payment": s.telegram_notify_payment,
                "telegram_notify_error": s.telegram_notify_error,
                "has_telegram_bot_token": s.telegram_bot_token_encrypted.is_some(),
                "has_google_maps_api_key": s.google_maps_api_key_encrypted.is_some(),
            }),
            webhook_url => format!("{}/api/webhooks/sumopod", laravel::config().app.url.trim_end_matches('/')),
        },
    ))
}

pub async fn update(Valid(form): Valid<UpdatePaymentSettingsForm>) -> laravel::Result<Redirect> {
    let mut s = CompanySetting::current().await?;

    update!(s {
        company_name: form.company_name.trim(),
        company_address: clean_opt(form.company_address),
        company_phone: clean_opt(form.company_phone),
        invoice_prefix: form.invoice_prefix.trim().to_uppercase(),
        payment_prefix: form.payment_prefix.trim().to_uppercase(),
        default_due_days: form.default_due_days,
        grace_period_days: form.grace_period_days,
        pregenerate_qris_on_invoice: form.pregenerate_qris_on_invoice,
        usage_tracking_enabled: form.usage_tracking_enabled,
        sumopod_environment: form.sumopod_environment.trim(),
        sumopod_sandbox_base_url: clean_opt(form.sumopod_sandbox_base_url),
        sumopod_live_base_url: clean_opt(form.sumopod_live_base_url),
        sumopod_webhook_verification_mode: form.sumopod_webhook_verification_mode.trim(),
        sumopod_fee_bearer: form.sumopod_fee_bearer.trim(),
        wa_gateway_url: clean_opt(form.wa_gateway_url).map(|u| u.trim_end_matches('/').to_string()),
        wa_basic_auth_user: clean_opt(form.wa_basic_auth_user),
        wa_device_id: clean_opt(form.wa_device_id),
        telegram_enabled: form.telegram_enabled,
        telegram_chat_id: clean_opt(form.telegram_chat_id),
        telegram_notify_payment: form.telegram_notify_payment,
        telegram_notify_error: form.telegram_notify_error,
    })
    .await?;

    if let Some(v) = clean_opt(form.sumopod_api_key) {
        update!(s { sumopod_api_key_encrypted: Some(v) }).await?;
    }
    if let Some(v) = clean_opt(form.sumopod_signing_secret) {
        update!(s { sumopod_signing_secret_encrypted: Some(v) }).await?;
    }
    if let Some(v) = clean_opt(form.sumopod_webhook_token) {
        update!(s { sumopod_webhook_token_encrypted: Some(v) }).await?;
    }
    if let Some(v) = clean_opt(form.wa_api_token) {
        update!(s { wa_api_token_encrypted: Some(v) }).await?;
    }
    if let Some(v) = clean_opt(form.wa_basic_auth_password) {
        update!(s { wa_basic_auth_password_encrypted: Some(v) }).await?;
    }
    if let Some(v) = clean_opt(form.telegram_bot_token) {
        update!(s { telegram_bot_token_encrypted: Some(v) }).await?;
    }
    if let Some(v) = clean_opt(form.google_maps_api_key) {
        update!(s { google_maps_api_key_encrypted: Some(v) }).await?;
    }

    inertia::flash("toast", "Payment and integration settings saved.")?;
    Ok(redirect!(edit))
}

pub async fn test_sumopod() -> laravel::Result<Redirect> {
    let (ok, message) = sumopod::test_connection().await;
    if ok {
        inertia::flash("toast", message)?;
    } else {
        inertia::flash("error", message)?;
    }
    Ok(redirect!(edit))
}

pub async fn test_telegram() -> laravel::Result<Redirect> {
    let (ok, message) = telegram::test_connection().await;
    if ok {
        inertia::flash("toast", message)?;
    } else {
        inertia::flash("error", message)?;
    }
    Ok(redirect!(edit))
}

fn clean_opt(value: Option<String>) -> Option<String> {
    value
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}
