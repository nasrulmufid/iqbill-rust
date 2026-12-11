use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use serde::Serialize;

use crate::models::{AuditLog, User, UserRole};

#[laravel::input]
#[validate(authenticated)]
pub struct StoreUserForm {
    #[validate(required, max_length(120))]
    pub name: String,
    pub email: Option<String>,
    pub username: Option<String>,
    pub phone: Option<String>,
    #[validate(required, one_of("super_admin", "finance", "noc", "customer"))]
    pub role: String,
    #[validate(required, min_length(8), max_length(128))]
    pub password: String,
    #[serde(default = "default_true")]
    pub is_active: bool,
    #[serde(default)]
    pub must_change_password: bool,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateUserForm {
    #[validate(required, max_length(120))]
    pub name: String,
    pub email: Option<String>,
    pub username: Option<String>,
    pub phone: Option<String>,
    #[validate(required, one_of("super_admin", "finance", "noc", "customer"))]
    pub role: String,
    pub password: Option<String>,
    #[serde(default = "default_true")]
    pub is_active: bool,
    #[serde(default)]
    pub must_change_password: bool,
}

#[laravel::query]
pub struct UsersQuery {
    pub search: Option<String>,
    pub role: Option<String>,
}

#[derive(Serialize)]
struct UserRow {
    id: i64,
    name: String,
    email: Option<String>,
    username: Option<String>,
    phone: Option<String>,
    role: UserRole,
    is_active: bool,
    must_change_password: bool,
    last_login_at: Option<String>,
    created_at: String,
}

fn default_true() -> bool {
    true
}

fn parse_role(value: &str) -> UserRole {
    match value {
        "super_admin" => UserRole::SuperAdmin,
        "finance" => UserRole::Finance,
        "noc" => UserRole::Noc,
        _ => UserRole::Customer,
    }
}

fn clean_opt(v: Option<String>) -> Option<String> {
    v.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

pub async fn index(Query(q): Query<UsersQuery>) -> laravel::Result<Page> {
    let search = q
        .search
        .as_deref()
        .map(str::trim)
        .unwrap_or("")
        .to_lowercase();
    let role_filter = q.role.as_deref().map(str::trim).unwrap_or("");

    let mut users = User::query().order_by(User::id.desc()).get().await?;
    if !role_filter.is_empty() && role_filter != "all" {
        let target_role = parse_role(role_filter);
        users.retain(|u| u.role == target_role);
    }
    if !search.is_empty() {
        users.retain(|u| {
            u.name.to_lowercase().contains(&search)
                || u.email
                    .as_deref()
                    .unwrap_or("")
                    .to_lowercase()
                    .contains(&search)
                || u.username
                    .as_deref()
                    .unwrap_or("")
                    .to_lowercase()
                    .contains(&search)
        });
    }

    let rows: Vec<UserRow> = users
        .into_iter()
        .map(|u| UserRow {
            id: u.id,
            name: u.name,
            email: u.email,
            username: u.username,
            phone: u.phone,
            role: u.role,
            is_active: u.is_active,
            must_change_password: u.must_change_password,
            last_login_at: u.last_login_at.map(|t| t.to_string()),
            created_at: u.created_at.to_string(),
        })
        .collect();

    Ok(inertia::render(
        "Admin/Users/Index",
        props! {
            users => rows,
            filters => serde_json::json!({
                "search": q.search.unwrap_or_default(),
                "role": if role_filter.is_empty() { "all" } else { role_filter },
            }),
        },
    ))
}

pub async fn store(
    Authenticated(actor): Authenticated<User>,
    Valid(form): Valid<StoreUserForm>,
) -> laravel::Result<Redirect> {
    let email = clean_opt(form.email).map(|e| e.to_lowercase());
    let username = clean_opt(form.username).map(|u| u.to_lowercase());
    let phone = clean_opt(form.phone);

    if email.is_none() && username.is_none() {
        inertia::flash("error", "Provide at least an email or username.")?;
        return Ok(Redirect::back());
    }

    if let Some(ref e) = email
        && User::query().filter(User::email.eq(e)).exists().await?
    {
        inertia::flash("error", format!("Email '{e}' is already registered."))?;
        return Ok(Redirect::back());
    }
    if let Some(ref un) = username
        && User::query()
            .filter(User::username.eq(un))
            .exists()
            .await?
    {
        inertia::flash("error", format!("Username '{un}' is already taken."))?;
        return Ok(Redirect::back());
    }

    let role = parse_role(&form.role);
    let created = create!(User {
        name: form.name.trim(),
        email,
        username,
        phone,
        role,
        password: form.password.as_str(),
        is_active: form.is_active,
        must_change_password: form.must_change_password,
    })
    .await?;

    let _ = create!(AuditLog {
        user_id: Some(actor.id),
        action: "user.created",
        auditable_type: "User",
        auditable_id: created.id,
        old_values: None::<serde_json::Value>,
        new_values: Some(serde_json::json!({
            "name": created.name,
            "role": form.role,
            "is_active": created.is_active,
        })),
        ip_address: None::<String>,
        created_at: Some(laravel::now()),
    })
    .await;

    inertia::flash("toast", format!("User '{}' created.", created.name))?;
    Ok(redirect!(index))
}

pub async fn update(
    Authenticated(actor): Authenticated<User>,
    mut user: User,
    Valid(form): Valid<UpdateUserForm>,
) -> laravel::Result<Redirect> {
    let email = clean_opt(form.email).map(|e| e.to_lowercase());
    let username = clean_opt(form.username).map(|u| u.to_lowercase());
    let phone = clean_opt(form.phone);

    if email.is_none() && username.is_none() {
        inertia::flash("error", "Provide at least an email or username.")?;
        return Ok(Redirect::back());
    }

    if user.id == actor.id && !form.is_active {
        inertia::flash("error", "You cannot deactivate your own account.")?;
        return Ok(Redirect::back());
    }

    let role = parse_role(&form.role);
    if user.id == actor.id && role != user.role {
        inertia::flash("error", "You cannot change your own role.")?;
        return Ok(Redirect::back());
    }

    if let Some(ref e) = email
        && User::query()
            .filter(User::email.eq(e) & User::id.ne(user.id))
            .exists()
            .await?
    {
        inertia::flash("error", format!("Email '{e}' is already registered."))?;
        return Ok(Redirect::back());
    }
    if let Some(ref un) = username
        && User::query()
            .filter(User::username.eq(un) & User::id.ne(user.id))
            .exists()
            .await?
    {
        inertia::flash("error", format!("Username '{un}' is already taken."))?;
        return Ok(Redirect::back());
    }

    let prev_role = user.role;
    let prev_active = user.is_active;
    let new_password = clean_opt(form.password);
    let password_changed = new_password.is_some();
    if let Some(ref pw) = new_password {
        if pw.len() < 8 {
            inertia::flash("error", "Password must be at least 8 characters.")?;
            return Ok(Redirect::back());
        }
        update!(user {
            name: form.name.trim(),
            email,
            username,
            phone,
            role,
            password: pw.as_str(),
            is_active: form.is_active,
            must_change_password: form.must_change_password,
            password_changed_at: Some(laravel::now()),
        })
        .await?;
    } else {
        update!(user {
            name: form.name.trim(),
            email,
            username,
            phone,
            role,
            is_active: form.is_active,
            must_change_password: form.must_change_password,
        })
        .await?;
    }

    if password_changed || prev_role != role || (prev_active && !form.is_active) {
        let _ = user.revoke_other_sessions(None).await;
    }

    let _ = create!(AuditLog {
        user_id: Some(actor.id),
        action: "user.updated",
        auditable_type: "User",
        auditable_id: user.id,
        old_values: None::<serde_json::Value>,
        new_values: Some(serde_json::json!({
            "name": user.name,
            "role": form.role,
            "is_active": user.is_active,
        })),
        ip_address: None::<String>,
        created_at: Some(laravel::now()),
    })
    .await;

    inertia::flash("toast", format!("User '{}' updated.", user.name))?;
    Ok(redirect!(index))
}

pub async fn toggle(
    Authenticated(actor): Authenticated<User>,
    mut user: User,
) -> laravel::Result<Redirect> {
    if user.id == actor.id {
        inertia::flash("error", "You cannot toggle your own active status.")?;
        return Ok(Redirect::back());
    }

    let next_active = !user.is_active;
    update!(user {
        is_active: next_active,
    })
    .await?;
    if !next_active {
        let _ = user.revoke_other_sessions(None).await;
    }

    let _ = create!(AuditLog {
        user_id: Some(actor.id),
        action: if next_active {
            "user.activated"
        } else {
            "user.deactivated"
        },
        auditable_type: "User",
        auditable_id: user.id,
        old_values: None::<serde_json::Value>,
        new_values: Some(serde_json::json!({ "is_active": next_active })),
        ip_address: None::<String>,
        created_at: Some(laravel::now()),
    })
    .await;

    inertia::flash(
        "toast",
        format!(
            "User '{}' {}.",
            user.name,
            if next_active { "activated" } else { "deactivated" }
        ),
    )?;
    Ok(redirect!(index))
}

pub async fn destroy(
    Authenticated(actor): Authenticated<User>,
    user: User,
) -> laravel::Result<Redirect> {
    if user.id == actor.id {
        inertia::flash("error", "You cannot delete your own account.")?;
        return Ok(Redirect::back());
    }

    let deleted_id = user.id;
    let deleted_name = user.name.clone();
    user.delete().await?;

    let _ = create!(AuditLog {
        user_id: Some(actor.id),
        action: "user.deleted",
        auditable_type: "User",
        auditable_id: deleted_id,
        old_values: Some(serde_json::json!({ "name": deleted_name })),
        new_values: None::<serde_json::Value>,
        ip_address: None::<String>,
        created_at: Some(laravel::now()),
    })
    .await;

    inertia::flash("toast", format!("User '{deleted_name}' deleted."))?;
    Ok(redirect!(index))
}
