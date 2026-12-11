use laravel::crypt::Encrypted;
use laravel::model::{BelongsTo, BelongsToMany, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::{Timestamp, civil::Date};

use crate::models::{Package, Subscription, User};

#[model]
pub struct MikrotikRouter {
    pub id: i64,
    pub name: String,
    #[default]
    pub ros_version_type: String,
    pub host: String,
    #[default]
    pub api_port: i32,
    #[default]
    pub rest_port: i32,
    #[default]
    pub ssh_port: i32,
    #[default]
    pub use_ssl: bool,
    pub username: String,
    #[serde(skip)]
    pub password_encrypted: Encrypted<String>,
    #[default]
    pub isolir_address_list: String,
    pub isolir_profile_name: Option<String>,
    #[default]
    pub is_active: bool,
    #[default]
    pub is_reachable: bool,
    pub last_health_check_at: Option<Timestamp>,
    pub last_health_error: Option<String>,
    pub ros_version: Option<String>,
    pub default_firewall_installed_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub subscriptions: HasMany<Subscription>,
    #[has_many]
    pub backups: HasMany<MikrotikBackup>,
    #[has_many]
    pub provisioning_logs: HasMany<MikrotikProvisioningLog>,
    #[belongs_to_many(
        table = "mikrotik_router_package",
        foreign_join_key = "mikrotik_router_id",
        related_join_key = "package_id"
    )]
    pub packages: BelongsToMany<Package>,
}

#[factory(MikrotikRouter)]
pub struct MikrotikRouterFactory;

impl MikrotikRouterFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<MikrotikRouter> {
        create!(MikrotikRouter {
            name: format!("Router {}", fake.word()),
            ros_version_type: "v7",
            host: "192.168.88.1",
            api_port: 8728,
            rest_port: 443,
            ssh_port: 22,
            use_ssl: false,
            username: "admin",
            password_encrypted: "router-secret",
            isolir_address_list: "ISOLIR",
            isolir_profile_name: Some("ISOLIR".to_string()),
            is_active: true,
            is_reachable: true,
            last_health_check_at: None::<Timestamp>,
            last_health_error: None::<String>,
            ros_version: None::<String>,
            default_firewall_installed_at: None::<Timestamp>,
        })
    }
}

#[model]
pub struct MikrotikBackup {
    pub id: i64,
    pub mikrotik_router_id: i64,
    #[default]
    pub backup_type: String,
    pub filename: String,
    pub file_path: String,
    #[default]
    pub file_size_bytes: i64,
    pub notes: Option<String>,
    pub created_by_user_id: Option<i64>,
    pub created_at: Option<Timestamp>,

    #[belongs_to(foreign_key = "mikrotik_router_id")]
    pub router: BelongsTo<MikrotikRouter>,
    #[belongs_to(foreign_key = "created_by_user_id")]
    pub created_by: BelongsTo<Option<User>>,
}

#[model]
pub struct MikrotikProvisioningLog {
    pub id: i64,
    pub subscription_id: i64,
    pub mikrotik_router_id: i64,
    pub action: String,
    pub trigger_source: String,
    pub is_success: bool,
    pub response_message: Option<String>,
    pub created_at: Option<Timestamp>,

    #[belongs_to]
    pub subscription: BelongsTo<Subscription>,
    #[belongs_to(foreign_key = "mikrotik_router_id")]
    pub router: BelongsTo<MikrotikRouter>,
}

#[model]
pub struct PppoeUsageLog {
    pub id: i64,
    pub subscription_id: i64,
    pub mikrotik_router_id: i64,
    pub session_id: Option<String>,
    pub address: Option<String>,
    #[default]
    pub rx_bytes_delta: i64,
    #[default]
    pub tx_bytes_delta: i64,
    #[default]
    pub last_counter_rx: i64,
    #[default]
    pub last_counter_tx: i64,
    #[default]
    pub uptime_seconds: i64,
    pub recorded_date: Date,
    pub recorded_at: Timestamp,

    #[belongs_to]
    pub subscription: BelongsTo<Subscription>,
    #[belongs_to(foreign_key = "mikrotik_router_id")]
    pub router: BelongsTo<MikrotikRouter>,
}
