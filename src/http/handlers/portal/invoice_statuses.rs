use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::models::{Invoice, InvoicePolicy, Subscription, User};

pub async fn show(
    Authenticated(user): Authenticated<User>,
    invoice: Invoice,
) -> laravel::Result<Json<Value>> {
    user.authorize(InvoicePolicy::view, &invoice).await?;
    let subscription = Subscription::find_or_fail(invoice.subscription_id).await?;

    let paid_at = invoice.paid_at.map(|t| {
        t.in_tz("Asia/Jakarta")
            .map(|z| z.strftime("%Y-%m-%d %H:%M:%S").to_string())
            .unwrap_or_else(|_| t.to_string())
    });

    Ok(Json(json!({
        "invoice_status": invoice.status,
        "paid_at": paid_at,
        "service_status": subscription.status,
    })))
}
