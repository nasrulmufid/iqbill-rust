use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Invoice, User};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum PaymentStatus {
    Pending,
    Paid,
    Failed,
    Expired,
    Cancelled,
}

#[model]
pub struct Payment {
    pub id: i64,
    pub invoice_id: i64,
    #[default]
    pub attempt_number: i32,
    pub payment_code: String,
    pub external_reference: Option<String>,
    #[default]
    pub gateway: String,
    pub amount: Decimal,
    #[default]
    pub gateway_fee: Decimal,
    #[default]
    pub net_amount: Decimal,
    pub qris_string: Option<String>,
    pub payment_url: Option<String>,
    pub qris_expires_at: Option<Timestamp>,
    #[default]
    pub status: PaymentStatus,
    pub paid_at: Option<Timestamp>,
    pub settled_at: Option<Timestamp>,
    pub recorded_by_user_id: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub invoice: BelongsTo<Invoice>,
    #[belongs_to(foreign_key = "recorded_by_user_id")]
    pub recorded_by: BelongsTo<Option<User>>,
}

#[factory(Payment)]
pub struct PaymentFactory;

impl PaymentFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Payment> {
        let num = fake.unique().number(10000..=99999);
        create!(Payment {
            invoice: Invoice::factory(),
            attempt_number: 1,
            payment_code: format!("PAY-202612-{num}"),
            external_reference: None::<String>,
            gateway: "sumopod_qris",
            amount: Decimal::from(150_000),
            gateway_fee: Decimal::from(0),
            net_amount: Decimal::from(150_000),
            qris_string: None::<String>,
            payment_url: None::<String>,
            qris_expires_at: None::<Timestamp>,
            status: PaymentStatus::Pending,
            paid_at: None::<Timestamp>,
            settled_at: None::<Timestamp>,
            recorded_by_user_id: None::<i64>,
        })
    }
}

#[model]
pub struct PaymentWebhookLog {
    pub id: i64,
    pub svix_id: Option<String>,
    pub external_reference: Option<String>,
    pub payment_code: Option<String>,
    pub event_type: String,
    pub verification_method: String,
    #[default]
    pub signature_valid: bool,
    pub http_status_returned: i32,
    pub processing_status: String,
    pub error_message: Option<String>,
    pub headers_json: Option<serde_json::Value>,
    pub payload_json: serde_json::Value,
    pub processed_at: Option<Timestamp>,
    pub created_at: Option<Timestamp>,
}
