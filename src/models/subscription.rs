use laravel::crypt::Encrypted;
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::{Timestamp, civil::Date};
use serde::{Deserialize, Serialize};

use crate::models::{Customer, Invoice, MikrotikProvisioningLog, MikrotikRouter, Package, PppoeUsageLog};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum SubscriptionStatus {
    PendingInstallation,
    Active,
    Isolated,
    Suspended,
    Terminated,
}

#[model]
pub struct Subscription {
    pub id: i64,
    pub customer_id: i64,
    pub package_id: i64,
    pub mikrotik_router_id: i64,
    pub service_username: String,
    #[serde(skip)]
    pub service_password_encrypted: Encrypted<String>,
    pub static_ip_address: Option<String>,
    pub isolir_profile_name: Option<String>,
    #[default]
    pub billing_day: i16,
    pub isolir_day: Option<i16>,
    #[default]
    pub auto_isolate: bool,
    pub next_billing_date: Date,
    #[default]
    pub status: SubscriptionStatus,
    pub activated_at: Option<Timestamp>,
    pub isolated_at: Option<Timestamp>,
    #[default]
    pub mikrotik_sync_status: String,
    pub mikrotik_pending_action: Option<String>,
    #[default]
    pub mikrotik_pending_notify: bool,
    pub mikrotik_pending_invoice_id: Option<i64>,
    #[default]
    pub mikrotik_sync_attempts: i32,
    pub mikrotik_last_sync_error: Option<String>,
    pub mikrotik_last_synced_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub customer: BelongsTo<Customer>,
    #[belongs_to]
    pub package: BelongsTo<Package>,
    #[belongs_to(foreign_key = "mikrotik_router_id")]
    pub router: BelongsTo<MikrotikRouter>,
    #[has_many]
    pub invoices: HasMany<Invoice>,
    #[has_many]
    pub provisioning_logs: HasMany<MikrotikProvisioningLog>,
    #[has_many]
    pub usage_logs: HasMany<PppoeUsageLog>,
}

#[factory(Subscription)]
pub struct SubscriptionFactory;

impl SubscriptionFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Subscription> {
        let num = fake.unique().number(10000..=99999);
        create!(Subscription {
            customer: Customer::factory(),
            package: Package::factory(),
            router: MikrotikRouter::factory(),
            service_username: format!("pppoe_{num}"),
            service_password_encrypted: "pppoe-secret",
            static_ip_address: None::<String>,
            isolir_profile_name: None::<String>,
            billing_day: 1,
            isolir_day: None::<i16>,
            auto_isolate: true,
            next_billing_date: Date::constant(2026, 12, 1),
            status: SubscriptionStatus::Active,
            activated_at: Some(laravel::now()),
            isolated_at: None::<Timestamp>,
            mikrotik_sync_status: "synced",
            mikrotik_pending_action: None::<String>,
            mikrotik_pending_notify: false,
            mikrotik_pending_invoice_id: None::<i64>,
            mikrotik_sync_attempts: 0,
            mikrotik_last_sync_error: None::<String>,
            mikrotik_last_synced_at: None::<Timestamp>,
        })
    }
}
