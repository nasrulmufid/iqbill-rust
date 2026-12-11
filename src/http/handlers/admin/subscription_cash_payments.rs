use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::prelude::*;

use crate::actions::billing;
use crate::models::{Subscription, User};

pub async fn store(
    Authenticated(actor): Authenticated<User>,
    subscription: Subscription,
    request: Request,
) -> laravel::Result<Redirect> {
    let ip = request.ip().to_string();
    let (invoice, payment) =
        billing::receive_cash(&subscription, None, Some(&actor), Some(&ip)).await?;

    inertia::flash(
        "toast",
        format!(
            "Cash payment {} recorded for invoice {} and service validity extended.",
            payment.payment_code, invoice.invoice_number
        ),
    )?;

    Ok(Redirect::back())
}
