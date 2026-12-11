use laravel::inertia;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;

use crate::http::handlers::admin::customers;
use crate::models::{Customer, User, UserRole};

#[laravel::input]
#[validate(authenticated)]
pub struct PortalAccountForm {
    #[validate(required, max_length(80))]
    pub username: String,
    pub email: Option<String>,
    pub password: Option<String>,
    #[serde(default = "default_true")]
    pub is_active: bool,
}

fn default_true() -> bool {
    true
}

pub async fn store(
    mut customer: Customer,
    Valid(form): Valid<PortalAccountForm>,
) -> laravel::Result<Redirect> {
    let username = form.username.trim().to_string();
    let email = form
        .email
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_lowercase);
    let new_password = form
        .password
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    if let Some(ref pwd) = new_password
        && pwd.chars().count() < 8
    {
        invalid!(password => "Portal password must be at least 8 characters.");
    }

    if let Some(uid) = customer.user_id
        && let Some(mut user) = User::find(uid).await?
    {
        if user.role != UserRole::Customer {
            return Err(laravel::abort_with(
                403,
                "Cannot modify a non-customer staff account from Customer Portal settings.",
            ));
        }
        let prev_active = user.is_active;
        let dup_user = User::query()
            .filter(User::username.eq(&username) & User::id.ne(user.id))
            .exists()
            .await?;
        if dup_user {
            invalid!(username => "Portal username is already taken.");
        }

        if let Some(ref e) = email {
            let dup_email = User::query()
                .filter(User::email.eq(e) & User::id.ne(user.id))
                .exists()
                .await?;
            if dup_email {
                invalid!(email => "Email is already used by another user.");
            }
        }

        update!(user {
            name: customer.full_name.as_str(),
            username: Some(username),
            email,
            is_active: form.is_active,
        })
        .await?;

        let changed_password = new_password.is_some();
        if let Some(pwd) = new_password {
            update!(user {
                password: pwd.as_str(),
            })
            .await?;
        }
        if changed_password || (prev_active && !form.is_active) {
            let _ = user.revoke_other_sessions(None).await;
        }
    } else {
        let Some(pwd) = new_password else {
            invalid!(password => "Password is required when creating a new portal account.");
        };

        if User::query()
            .filter(User::username.eq(&username))
            .exists()
            .await?
        {
            invalid!(username => "Portal username is already taken.");
        }

        if let Some(ref e) = email
            && User::query().filter(User::email.eq(e)).exists().await?
        {
            invalid!(email => "Email is already used by another user.");
        }

        let user = create!(User {
            name: customer.full_name.as_str(),
            email,
            username: Some(username),
            phone: None::<String>,
            email_verified_at: Some(laravel::now()),
            password: pwd.as_str(),
            role: UserRole::Customer,
            is_active: form.is_active,
            must_change_password: false,
            password_changed_at: None::<Timestamp>,
            last_login_at: None::<Timestamp>,
        })
        .await?;

        update!(customer {
            user_id: Some(user.id),
        })
        .await?;
    }

    inertia::flash("toast", "Customer portal account saved.")?;
    Ok(redirect!(customers::show, &customer))
}
