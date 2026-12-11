use laravel::auth::{Authenticatable, RememberToken};
use laravel::db;
use laravel::hash::PasswordHash;
use laravel::model::{Faker, HasMany, HasOne, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{AuditLog, Customer};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum UserRole {
    SuperAdmin,
    Finance,
    Noc,
    Customer,
}

impl UserRole {
    pub fn is_staff(self) -> bool {
        matches!(self, Self::SuperAdmin | Self::Finance | Self::Noc)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::SuperAdmin => "super_admin",
            Self::Finance => "finance",
            Self::Noc => "noc",
            Self::Customer => "customer",
        }
    }
}

#[model]
#[derive(Authenticatable)]
pub struct User {
    pub id: i64,
    pub name: String,
    pub email: Option<String>,
    pub username: Option<String>,
    pub phone: Option<String>,
    pub email_verified_at: Option<Timestamp>,
    #[serde(skip)]
    pub password: PasswordHash,
    #[default]
    pub role: UserRole,
    #[default]
    pub is_active: bool,
    #[default]
    pub must_change_password: bool,
    pub password_changed_at: Option<Timestamp>,
    pub last_login_at: Option<Timestamp>,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_one]
    pub customer: HasOne<Option<Customer>>,
    #[has_many]
    pub audit_logs: HasMany<AuditLog>,
}

impl User {
    pub fn requires_initial_password_change(&self) -> bool {
        self.role == UserRole::SuperAdmin
            && self.must_change_password
            && self.password_changed_at.is_none()
    }

    pub fn has_role(&self, roles: &[UserRole]) -> bool {
        roles.contains(&self.role)
    }

    pub async fn revoke_other_sessions(&self, except_session_id: Option<&str>) -> laravel::Result<()> {
        let mut query = db::table("sessions").filter(db::col("user_id").eq(self.id));
        if let Some(session_id) = except_session_id.filter(|s| !s.is_empty()) {
            query = query.filter(db::col("id").ne(session_id));
        }
        let _ = query.delete().await;
        Ok(())
    }
}

#[factory(User)]
pub struct UserFactory;

impl UserFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<User> {
        create!(User {
            name: fake.name(),
            email: Some(fake.unique().email()),
            username: None::<String>,
            phone: None::<String>,
            email_verified_at: Some(laravel::now()),
            password: "password",
            role: UserRole::Customer,
            is_active: true,
            must_change_password: false,
            password_changed_at: None::<Timestamp>,
            last_login_at: None::<Timestamp>,
        })
    }

    pub fn super_admin(self) -> Self {
        self.state(|user, _| user.role(UserRole::SuperAdmin))
    }

    pub fn finance(self) -> Self {
        self.state(|user, _| user.role(UserRole::Finance))
    }

    pub fn noc(self) -> Self {
        self.state(|user, _| user.role(UserRole::Noc))
    }

    pub fn customer(self) -> Self {
        self.state(|user, _| user.role(UserRole::Customer))
    }

    pub fn inactive(self) -> Self {
        self.state(|user, _| user.is_active(false))
    }

    pub fn must_change_password(self) -> Self {
        self.state(|user, _| {
            user.role(UserRole::SuperAdmin)
                .must_change_password(true)
                .password_changed_at(None::<Timestamp>)
        })
    }
}
