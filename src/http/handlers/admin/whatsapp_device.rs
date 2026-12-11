use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use serde_json::json;

use crate::models::CompanySetting;
use crate::services::gowa;

#[laravel::input]
#[validate(authenticated)]
pub struct TestWhatsappForm {
    #[validate(required, max_length(25))]
    pub phone: String,
    #[validate(required, max_length(1000))]
    pub message: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct PairCodeForm {
    #[validate(required, max_length(25))]
    pub phone: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateGowaSettingsForm {
    pub wa_gateway_url: Option<String>,
    pub wa_device_id: Option<String>,
    pub wa_basic_auth_user: Option<String>,
    pub wa_basic_auth_password: Option<String>,
    pub wa_api_token: Option<String>,
}

pub async fn index() -> laravel::Result<Page> {
    let device_status = gowa::get_devices().await;
    let settings = CompanySetting::current().await?;

    Ok(inertia::render(
        "Admin/Whatsapp/Device",
        props! {
            gateway_url => settings.wa_gateway_url,
            device_id => settings.wa_device_id,
            basic_auth_user => settings.wa_basic_auth_user,
            has_basic_auth_password => settings.wa_basic_auth_password_encrypted.is_some(),
            has_api_token => settings.wa_api_token_encrypted.is_some(),
            device_status,
        },
    ))
}

pub async fn qr() -> laravel::Result<Response> {
    let result = gowa::request_qr_login().await;
    Ok(Json(json!({
        "ok": result.ok,
        "qr_data_uri": result.qr_data_uri,
        "qr_link": result.qr_link,
        "duration": result.duration,
        "device_id": result.device_id,
        "message": result.message,
    }))
    .with_status(if result.ok { 200 } else { 502 }))
}

pub async fn pair_code(Valid(form): Valid<PairCodeForm>) -> laravel::Result<Response> {
    let (ok, code, message) = gowa::login_with_code(&form.phone).await;
    Ok(Json(json!({
        "ok": ok,
        "pair_code": code,
        "message": message,
    }))
    .with_status(if ok { 200 } else { 502 }))
}

pub async fn reconnect() -> laravel::Result<Redirect> {
    let (ok, msg) = gowa::reconnect_device().await;
    if ok {
        inertia::flash("toast", msg)?;
    } else {
        inertia::flash("error", msg)?;
    }
    Ok(redirect!(index))
}

pub async fn logout() -> laravel::Result<Redirect> {
    let (ok, msg) = gowa::logout_device().await;
    if ok {
        inertia::flash("toast", msg)?;
    } else {
        inertia::flash("error", msg)?;
    }
    Ok(redirect!(index))
}

pub async fn update_settings(
    Valid(form): Valid<UpdateGowaSettingsForm>,
) -> laravel::Result<Redirect> {
    let mut settings = CompanySetting::current().await?;
    let clean_url = form
        .wa_gateway_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|u| u.trim_end_matches('/').to_string());

    let origin_changed = settings.wa_gateway_url.as_deref() != clean_url.as_deref();

    update!(settings {
        wa_gateway_url: clean_url,
        wa_device_id: form
            .wa_device_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string),
        wa_basic_auth_user: form
            .wa_basic_auth_user
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string),
    })
    .await?;

    if origin_changed {
        update!(settings {
            wa_basic_auth_password_encrypted: None::<String>,
            wa_api_token_encrypted: None::<String>,
        })
        .await?;
    }

    if let Some(pw) = form
        .wa_basic_auth_password
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        update!(settings {
            wa_basic_auth_password_encrypted: Some(pw),
        })
        .await?;
    }
    if let Some(tok) = form
        .wa_api_token
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        update!(settings {
            wa_api_token_encrypted: Some(tok),
        })
        .await?;
    }

    inertia::flash("toast", "Go-WhatsApp gateway settings saved.")?;
    Ok(redirect!(index))
}

pub async fn test_send(Valid(form): Valid<TestWhatsappForm>) -> laravel::Result<Redirect> {
    let (ok, resp) = gowa::send_message(&form.phone, &form.message).await;
    if ok {
        inertia::flash("toast", "Test WhatsApp message delivered.")?;
    } else {
        inertia::flash("error", format!("Failed sending test WhatsApp: {resp}"))?;
    }
    Ok(redirect!(index))
}
