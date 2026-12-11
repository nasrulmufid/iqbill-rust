use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::models::{CompanySetting, User, UserRole};

#[derive(Serialize)]
struct AuthUserSummary {
    id: i64,
    name: String,
    email: Option<String>,
    username: Option<String>,
    phone: Option<String>,
    role: UserRole,
    is_staff: bool,
    is_active: bool,
    must_change_password: bool,
    requires_initial_password_change: bool,
}

impl From<User> for AuthUserSummary {
    fn from(user: User) -> Self {
        let requires_initial_password_change = user.requires_initial_password_change();
        let is_staff = user.role.is_staff();
        Self {
            id: user.id,
            name: user.name,
            email: user.email,
            username: user.username,
            phone: user.phone,
            role: user.role,
            is_staff,
            is_active: user.is_active,
            must_change_password: user.must_change_password,
            requires_initial_password_change,
        }
    }
}

pub struct HandleInertiaRequests;

fn format_jakarta_date() -> String {
    let now = laravel::now()
        .timestamp()
        .in_tz("Asia/Jakarta")
        .unwrap_or_else(|_| laravel::now());
    let months = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let m = months.get((now.month() as usize).saturating_sub(1)).copied().unwrap_or("Jan");
    format!("{:02} {m} {} WIB", now.day(), now.year())
}

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let user = request.user::<User>().await?.map(AuthUserSummary::from);
        let settings = CompanySetting::query()
            .order_by(CompanySetting::id.asc())
            .first()
            .await
            .ok()
            .flatten();

        let company_name = settings
            .as_ref()
            .map(|s| s.company_name.clone())
            .filter(|n| !n.trim().is_empty())
            .unwrap_or_else(|| {
                let configured = laravel::config().app.name.clone();
                if configured.trim().is_empty() {
                    "IQ Bill".to_string()
                } else {
                    configured
                }
            });

        let sumopod_env = settings
            .as_ref()
            .map(|s| s.sumopod_environment.clone())
            .unwrap_or_else(|| "sandbox".to_string());

        let status = request
            .session()
            .ok()
            .and_then(|session| session.get::<String>("status"));

        Ok(props! {
            appName => company_name,
            auth => serde_json::json!({ "user": user }),
            flashStatus => status,
            sumopodEnvironment => sumopod_env,
            jakartaDate => format_jakarta_date(),
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }

    fn configure(&self, config: inertia::Config) -> inertia::Config {
        config.encrypt_history(true)
    }
}
