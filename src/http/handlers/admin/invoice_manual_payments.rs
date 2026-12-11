use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::prelude::*;

use crate::actions::billing;
use crate::models::{Invoice, InvoiceStatus, Subscription, User};

pub async fn store(
    Authenticated(actor): Authenticated<User>,
    invoice: Invoice,
    request: Request,
) -> laravel::Result<Redirect> {
    if matches!(invoice.status, InvoiceStatus::Paid | InvoiceStatus::Cancelled) {
        inertia::flash("error", "Invoice cannot be marked as paid.")?;
        return Ok(Redirect::back());
    }

    let subscription = Subscription::find_or_fail(invoice.subscription_id).await?;
    let ip = request.ip().to_string();

    billing::receive_cash(&subscription, Some(&invoice), Some(&actor), Some(&ip)).await?;

    inertia::flash(
        "toast",
        "Cash payment recorded and service validity extended.",
    )?;

    Ok(Redirect::back())
}
