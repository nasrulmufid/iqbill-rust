use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde_json::json;

use crate::models::{Invoice, InvoicePolicy, InvoiceStatus, User};
use crate::services::sumopod;

pub async fn store(
    Authenticated(user): Authenticated<User>,
    invoice: Invoice,
) -> laravel::Result<Response> {
    user.authorize(InvoicePolicy::pay, &invoice).await?;

    if matches!(invoice.status, InvoiceStatus::Paid | InvoiceStatus::Cancelled) {
        return Ok(Json(json!({ "message": "Invoice is not payable." })).with_status(422));
    }

    match sumopod::get_or_create_active_session(&invoice).await {
        Ok(payment) => {
            let amount = payment
                .amount
                .to_string()
                .parse::<f64>()
                .unwrap_or(0.0)
                .round() as i64;
            Ok(Json(json!({
                "payment_code": payment.payment_code,
                "amount": amount,
                "status": payment.status,
                "qris_string": payment.qris_string,
                "payment_url": payment.payment_url,
                "qris_expires_at": payment.qris_expires_at.map(|t| t.to_string()),
            }))
            .into_response())
        }
        Err(msg) => Ok(Json(json!({ "message": msg })).with_status(422)),
    }
}
