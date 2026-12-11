use laravel::auth::Auth;
use laravel::hash::{self, Password};
use laravel::inertia::{self, Inertia, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::{ValidRequest, invalid};

use crate::http::handlers::{admin, auth::initial_passwords, portal};
use crate::models::{CompanySetting, User};

#[laravel::input]
#[validate(anyone)]
pub struct LoginForm {
    #[validate(required, max_length(150))]
    pub email: String,
    #[validate(required)]
    pub password: Password,
    #[serde(default)]
    pub remember: bool,
}

#[laravel::auth::page(login)]
pub async fn create() -> laravel::Result<Page> {
    let company_name = CompanySetting::query()
        .order_by(CompanySetting::id.asc())
        .first()
        .await
        .ok()
        .flatten()
        .map(|s| s.company_name)
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| "IQ Bill".to_string());

    Ok(inertia::render("Auth/Login", props! { company_name }))
}

pub async fn store(
    auth: Auth<User>,
    login: ValidRequest<LoginForm>,
) -> laravel::Result<Redirect> {
    let identifier = login.email.trim();
    let ip = login.request().ip();
    let user_limit = Limit::per_minute(5);
    let ip_limit = Limit::per_minute(25);

    let user_key = format!("login:{}|{}", identifier.to_lowercase(), ip);
    let ip_key = format!("login-ip|{}", ip);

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
        User::query()
            .filter(User::username.eq(identifier))
            .first()
            .await?
    };

    let Some(mut user) = user else {
        rate_limit::hit(&user_key, user_limit).await?;
        rate_limit::hit(&ip_key, ip_limit).await?;
        invalid!(email => "Invalid email/username or password.");
    };

    if !hash::check(&login.password, &user.password).await {
        rate_limit::hit(&user_key, user_limit).await?;
        rate_limit::hit(&ip_key, ip_limit).await?;
        invalid!(email => "Invalid email/username or password.");
    }

    if !user.is_active {
        rate_limit::hit(&user_key, user_limit).await?;
        rate_limit::hit(&ip_key, ip_limit).await?;
        invalid!(email => "Your account is inactive.");
    }

    rate_limit::clear(&user_key).await?;
    auth.login(&user).remember(login.remember).await?;

    let _ = update!(user {
        last_login_at: Some(laravel::now()),
    })
    .await;

    if user.requires_initial_password_change() {
        return Ok(redirect!(initial_passwords::edit));
    }

    if user.role.is_staff() {
        return Ok(Redirect::intended(admin::dashboard::show, ()));
    }

    Ok(Redirect::intended(portal::dashboard::show, ()))
}

pub async fn destroy(auth: Auth<User>, inertia: Inertia) -> laravel::Result<Redirect> {
    auth.logout().await?;
    inertia.clear_history();

    Ok(redirect!(create))
}
