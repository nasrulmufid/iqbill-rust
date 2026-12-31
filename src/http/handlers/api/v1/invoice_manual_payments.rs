use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions::billing;
use crate::models::{Invoice, InvoiceStatus, Subscription, User};

pub async fn store(
    Authenticated(actor): Authenticated<User>,
    invoice: Invoice,
    request: Request,
) -> laravel::Result<Response> {
    if matches!(invoice.status, InvoiceStatus::Paid | InvoiceStatus::Cancelled) {
        return Err(laravel::abort_with(422, "Invoice cannot be marked as paid."));
    }

    let subscription = Subscription::find_or_fail(invoice.subscription_id).await?;
    let ip = request.ip().to_string();

    billing::receive_cash(&subscription, Some(&invoice), Some(&actor), Some(&ip)).await?;

    let updated = Invoice::find_or_fail(invoice.id).await?;
    let updated_sub = Subscription::find_or_fail(subscription.id).await?;

    Ok(Json(serde_json::json!({
        "message": "Cash payment recorded and service validity extended.",
        "invoice": {
            "id": updated.id,
            "invoice_number": updated.invoice_number,
            "status": updated.status,
            "paid_at": updated.paid_at.map(|t| t.to_string()),
        },
        "subscription": {
            "id": updated_sub.id,
            "status": updated_sub.status,
            "next_billing_date": updated_sub.next_billing_date.to_string(),
        }
    }))
    .into_response())
}
