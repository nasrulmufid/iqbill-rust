use laravel::auth::policy;
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::time::{Timestamp, civil::Date};
use serde::{Deserialize, Serialize};

use crate::models::{Customer, Payment, Subscription, User, UserRole};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum InvoiceStatus {
    Unpaid,
    Paid,
    Overdue,
    Cancelled,
}

#[model]
pub struct Invoice {
    pub id: i64,
    pub invoice_number: String,
    pub public_token: String,
    pub subscription_id: i64,
    pub customer_id: i64,
    pub billing_period_start: Date,
    pub billing_period_end: Date,
    pub subtotal: Decimal,
    #[default]
    pub tax_amount: Decimal,
    #[default]
    pub gateway_fee_charged: Decimal,
    pub total_amount: Decimal,
    #[default]
    pub payment_attempt_count: i32,
    #[default]
    pub status: InvoiceStatus,
    pub due_date: Date,
    pub paid_at: Option<Timestamp>,
    pub cancelled_reason: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub subscription: BelongsTo<Subscription>,
    #[belongs_to]
    pub customer: BelongsTo<Customer>,
    #[has_many]
    pub payments: HasMany<Payment>,
}

pub struct InvoicePolicy;

#[policy]
impl InvoicePolicy {
    pub async fn view(user: &User, invoice: &Invoice) -> laravel::Result<bool> {
        if !user.is_active {
            return Ok(false);
        }

        if user.has_role(&[UserRole::SuperAdmin, UserRole::Finance, UserRole::Noc]) {
            return Ok(true);
        }

        let customer = Customer::query()
            .filter(Customer::user_id.eq(user.id))
            .first()
            .await?;

        Ok(customer.is_some_and(|c| c.id == invoice.customer_id))
    }

    pub async fn pay(user: &User, invoice: &Invoice) -> laravel::Result<bool> {
        if !user.is_active {
            return Ok(false);
        }

        let customer = Customer::query()
            .filter(Customer::user_id.eq(user.id))
            .first()
            .await?;

        Ok(customer.is_some_and(|c| c.id == invoice.customer_id))
    }
}

#[factory(Invoice)]
pub struct InvoiceFactory;

impl InvoiceFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Invoice> {
        let num = fake.unique().number(10000..=99999);
        create!(Invoice {
            invoice_number: format!("INV-202612-{num}"),
            public_token: format!("tok_{num}_{}", fake.unique().number(1000..=9999)),
            subscription: Subscription::factory(),
            customer: Customer::factory(),
            billing_period_start: Date::constant(2026, 12, 1),
            billing_period_end: Date::constant(2026, 12, 31),
            subtotal: Decimal::from(150_000),
            tax_amount: Decimal::from(0),
            gateway_fee_charged: Decimal::from(0),
            total_amount: Decimal::from(150_000),
            payment_attempt_count: 0,
            status: InvoiceStatus::Unpaid,
            due_date: Date::constant(2026, 12, 8),
            paid_at: None::<Timestamp>,
            cancelled_reason: None::<String>,
        })
    }
}
