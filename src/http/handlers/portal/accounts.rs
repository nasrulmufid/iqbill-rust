use std::collections::HashMap;

use laravel::auth::{Auth, Authenticated};
use laravel::hash::{self, Password};
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;

use crate::models::{CompanySetting, Customer, MikrotikRouter, Package, Subscription, User};

#[laravel::input]
#[validate(authenticated)]
pub struct UpdatePortalProfileForm {
    pub email: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdatePortalPasswordForm {
    #[validate(required)]
    pub current_password: Password,
    #[validate(required, confirmed)]
    pub password: Password,
}

#[derive(Serialize)]
struct AccountSubRow {
    id: i64,
    service_username: String,
    package_name: String,
    router_name: String,
    next_billing_date: String,
    status: String,
}

pub async fn edit(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let customer = Customer::query()
        .filter(Customer::user_id.eq(user.id))
        .first()
        .await?;
    let company = CompanySetting::current().await?;

    let subscriptions: Vec<AccountSubRow> = if let Some(ref cust) = customer {
        let packages: HashMap<i64, Package> = Package::all()
            .await?
            .into_iter()
            .map(|p| (p.id, p))
            .collect();
        let routers: HashMap<i64, MikrotikRouter> = MikrotikRouter::all()
            .await?
            .into_iter()
            .map(|r| (r.id, r))
            .collect();

        Subscription::query()
            .filter(Subscription::customer_id.eq(cust.id))
            .order_by(Subscription::id.desc())
            .get()
            .await?
            .into_iter()
            .map(|s| AccountSubRow {
                id: s.id,
                service_username: s.service_username,
                package_name: packages
                    .get(&s.package_id)
                    .map(|p| p.name.clone())
                    .unwrap_or_else(|| "-".to_string()),
                router_name: routers
                    .get(&s.mikrotik_router_id)
                    .map(|r| r.name.clone())
                    .unwrap_or_else(|| "-".to_string()),
                next_billing_date: s.next_billing_date.to_string(),
                status: serde_json::to_string(&s.status)
                    .map(|v| v.trim_matches('"').to_string())
                    .unwrap_or_else(|_| "active".to_string()),
            })
            .collect()
    } else {
        Vec::new()
    };

    Ok(inertia::render(
        "Portal/Account",
        props! {
            profile => serde_json::json!({
                "name": user.name,
                "username": user.username,
                "email": user.email,
                "phone": user.phone,
            }),
            customer => customer.map(|c| serde_json::json!({
                "customer_code": c.customer_code,
                "full_name": c.full_name,
                "phone_whatsapp": c.phone_whatsapp,
                "installation_address": c.installation_address,
            })),
            subscriptions,
            company => serde_json::json!({
                "company_name": company.company_name,
                "company_phone": company.company_phone,
            }),
        },
    ))
}

pub async fn update_profile(
    Authenticated(mut user): Authenticated<User>,
    Valid(form): Valid<UpdatePortalProfileForm>,
) -> laravel::Result<Redirect> {
    let email = form
        .email
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_lowercase);

    if let Some(ref e) = email {
        if !e.contains('@') || e.len() > 150 {
            invalid!(email => "Please enter a valid email address.");
        }
        let dup = User::query()
            .filter(User::email.eq(e) & User::id.ne(user.id))
            .exists()
            .await?;
        if dup {
            invalid!(email => "This email address is already in use by another account.");
        }
    }

    update!(user {
        email: email.clone(),
    })
    .await?;

    if let Some(mut customer) = Customer::query()
        .filter(Customer::user_id.eq(user.id))
        .first()
        .await?
    {
        update!(customer { email }).await?;
    }

    inertia::flash("toast", "Contact email updated successfully.")?;
    Ok(Redirect::back())
}

pub async fn update_password(
    auth: Auth<User>,
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<UpdatePortalPasswordForm>,
) -> laravel::Result<Redirect> {
    if form.password.as_str().chars().count() < 8 {
        invalid!(password => "New password must be at least 8 characters.");
    }

    if !hash::check(&form.current_password, &user.password).await {
        invalid!(current_password => "Current password does not match.");
    }

    auth.update_password(&form.password).await?;

    inertia::flash("toast", "Portal password updated successfully.")?;
    Ok(Redirect::back())
}
