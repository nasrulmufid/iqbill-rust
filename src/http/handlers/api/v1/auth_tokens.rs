use laravel::auth::Authenticated;
use laravel::hash::{self, Password};
use laravel::model::update;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::{ValidRequest, invalid};
use serde::Serialize;

use crate::models::{CompanySetting, PersonalAccessToken, User, UserRole};

#[laravel::input]
#[validate(anyone)]
pub struct ApiLoginInput {
    #[validate(required, max_length(150))]
    pub identifier: String,
    #[validate(required)]
    pub password: Password,
    pub device_name: Option<String>,
}

#[derive(Serialize)]
struct AuthUserPayload {
    id: i64,
    name: String,
    email: Option<String>,
    username: Option<String>,
    phone: Option<String>,
    role: UserRole,
    can_manage_finance: bool,
    can_manage_noc: bool,
}

#[derive(Serialize)]
struct CompanyPayload {
    name: String,
    phone: Option<String>,
}

impl AuthUserPayload {
    fn from_user(user: &User) -> Self {
        Self {
            id: user.id,
            name: user.name.clone(),
            email: user.email.clone(),
            username: user.username.clone(),
            phone: user.phone.clone(),
            role: user.role,
            can_manage_finance: matches!(user.role, UserRole::SuperAdmin | UserRole::Finance),
            can_manage_noc: matches!(user.role, UserRole::SuperAdmin | UserRole::Noc),
        }
    }
}

async fn company_payload() -> CompanyPayload {
    let setting = CompanySetting::query()
        .order_by(CompanySetting::id.asc())
        .first()
        .await
        .ok()
        .flatten();

    let name = setting
        .as_ref()
        .map(|s| s.company_name.trim().to_string())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "IQ Bill".to_string());

    CompanyPayload {
        name,
        phone: setting.and_then(|s| s.company_phone),
    }
}

pub async fn store(login: ValidRequest<ApiLoginInput>) -> laravel::Result<Response> {
    let identifier = login.identifier.trim();
    let ip = login.request().ip();
    let user_limit = Limit::per_minute(5);
    let ip_limit = Limit::per_minute(25);

    let user_key = format!("api-login:{}|{}", identifier.to_lowercase(), ip);
    let ip_key = format!("api-login-ip|{}", ip);

    if let Err(err) = rate_limit::check(&user_key, user_limit).await? {
        return Err(err.into());
    }
    if let Err(err) = rate_limit::check(&ip_key, ip_limit).await? {
        return Err(err.into());
    }

    let user = if identifier.contains('@') {
        User::query()
            .filter(User::email.eq(identifier.to_lowercase()))
            .first()
            .await?
    } else {
        User::query().filter(User::username.eq(identifier)).first().await?
    };

    let Some(mut user) = user else {
        rate_limit::hit(&user_key, user_limit).await?;
        rate_limit::hit(&ip_key, ip_limit).await?;
        invalid!(identifier => "Invalid email/username or password.");
    };

    if !hash::check(&login.password, &user.password).await {
        rate_limit::hit(&user_key, user_limit).await?;
        rate_limit::hit(&ip_key, ip_limit).await?;
        invalid!(identifier => "Invalid email/username or password.");
    }

    if !user.is_active {
        rate_limit::hit(&user_key, user_limit).await?;
        rate_limit::hit(&ip_key, ip_limit).await?;
        invalid!(identifier => "Your account is inactive.");
    }

    if !user.role.is_staff() {
        return Err(laravel::abort_with(
            403,
            "Mobile v1 is restricted to Staff / NOC accounts.",
        ));
    }

    if user.requires_initial_password_change() {
        return Err(laravel::abort_with(
            403,
            "Initial Super Admin password change is required on the web panel before using mobile.",
        ));
    }

    rate_limit::clear(&user_key).await?;

    let device_name = login.device_name.as_deref().unwrap_or("IQ Bill Android");
    let (token_record, plain_token) = PersonalAccessToken::issue(&user, device_name).await?;

    let _ = update!(user {
        last_login_at: Some(laravel::now()),
    })
    .await;

    let company = company_payload().await;

    Ok(Json(serde_json::json!({
        "token": plain_token,
        "token_type": "Bearer",
        "expires_at": token_record.expires_at.map(|t| t.to_string()),
        "user": AuthUserPayload::from_user(&user),
        "company": company,
    }))
    .with_status(201))
}

pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Response> {
    let company = company_payload().await;
    Ok(Json(serde_json::json!({
        "user": AuthUserPayload::from_user(&user),
        "company": company,
    }))
    .into_response())
}

pub async fn destroy(request: Request) -> laravel::Result<Response> {
    if let Some(plain_token) = request.bearer_token() {
        PersonalAccessToken::revoke_plain_token(plain_token).await?;
    }

    Ok(Json(serde_json::json!({
        "message": "Logged out successfully."
    }))
    .into_response())
}
