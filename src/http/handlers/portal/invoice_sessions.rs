use laravel::auth::Authenticated;
use laravel::http::Request;
use laravel::prelude::*;
use serde_json::json;

use crate::models::{Invoice, InvoicePolicy, InvoiceStatus, User};
use crate::services::sumopod;

pub async fn store(
    Authenticated(user): Authenticated<User>,
    invoice: Invoice,
    request: Request,
) -> laravel::Result<Response> {
    user.authorize(InvoicePolicy::pay, &invoice).await?;

    if matches!(invoice.status, InvoiceStatus::Paid | InvoiceStatus::Cancelled) {
        return Ok(Json(json!({ "message": "Invoice is not payable." })).with_status(422));
    }

    let raw_bytes: &[u8] = request.content().map(|b| b.as_ref()).unwrap_or(&[]);
    let force_new = serde_json::from_slice::<serde_json::Value>(raw_bytes)
        .ok()
        .and_then(|v| v["force_new"].as_bool())
        .unwrap_or(false);

    match sumopod::get_or_create_active_session_with_options(&invoice, force_new).await {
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
