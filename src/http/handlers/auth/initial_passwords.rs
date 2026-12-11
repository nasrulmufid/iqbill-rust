use laravel::auth::{Auth, Authenticated};
use laravel::hash::{self, Password};
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};

use crate::http::handlers::admin;
use crate::models::{AuditLog, CompanySetting, User};

#[laravel::input]
#[validate(authenticated)]
pub struct InitialPasswordForm {
    #[validate(required)]
    pub current_password: Password,
    #[validate(required, confirmed)]
    pub password: Password,
}

pub async fn edit(Authenticated(user): Authenticated<User>) -> laravel::Result<Response> {
    if !user.requires_initial_password_change() {
        return Ok(redirect!(admin::dashboard::show).into_response());
    }

    let company_name = CompanySetting::query()
        .order_by(CompanySetting::id.asc())
        .first()
        .await
        .ok()
        .flatten()
        .map(|s| s.company_name)
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| "IQ Bill".to_string());

    let page: Page = inertia::render("Auth/ForcePasswordChange", props! { company_name });
    Ok(page.into_response())
}

pub async fn update(
    auth: Auth<User>,
    Authenticated(mut user): Authenticated<User>,
    form: ValidRequest<InitialPasswordForm>,
) -> laravel::Result<Redirect> {
    if !user.requires_initial_password_change() {
        return Ok(redirect!(admin::dashboard::show));
    }

    let new_password = form.password.as_str();
    if new_password.chars().count() < 12 {
        invalid!(password => "New password must be at least 12 characters long.");
    }
    if !new_password.chars().any(|c| c.is_ascii_alphabetic())
        || !new_password.chars().any(|c| c.is_ascii_digit())
    {
        invalid!(password => "New password must contain both letters and numbers.");
    }

    if !hash::check(&form.current_password, &user.password).await {
        invalid!(current_password => "Current password is incorrect.");
    }

    if hash::check(&form.password, &user.password).await {
        invalid!(password => "New password must be different from the initial deployment password.");
    }

    let ip = form.request().ip().to_string();
    auth.update_password(&form.password).await?;

    update!(user {
        must_change_password: false,
        password_changed_at: Some(laravel::now()),
    })
    .await?;

    create!(AuditLog {
        user_id: Some(user.id),
        action: "super_admin_initial_password_changed",
        auditable_type: "User",
        auditable_id: user.id,
        old_values: Some(serde_json::json!({ "must_change_password": true })),
        new_values: Some(serde_json::json!({ "must_change_password": false })),
        ip_address: Some(ip),
        created_at: Some(laravel::now()),
    })
    .await?;

    inertia::flash(
        "toast",
        "Super Admin password updated successfully. Initial deployment security setup is complete.",
    )?;

    Ok(redirect!(admin::dashboard::show))
}
