use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::prelude::*;
use laravel::validation::ValidRequest;

use crate::actions::billing;
use crate::models::{Invoice, User};

#[laravel::input]
#[validate(authenticated)]
pub struct VoidCashInput {
    #[validate(required, min_length(3), max_length(255))]
    pub reason: String,
}

pub async fn store(
    Authenticated(actor): Authenticated<User>,
    invoice: Invoice,
    form: ValidRequest<VoidCashInput>,
) -> laravel::Result<Redirect> {
    let ip = form.request().ip().to_string();
    let result =
        billing::void_cash_payment(&invoice, &form.reason, Some(&actor), Some(&ip)).await?;

    let isolate_note = if result.re_isolated {
        " Subscription status reverted to ISOLATED (queued for MikroTik sync)."
    } else {
        ""
    };

    inertia::flash(
        "toast",
        format!(
            "Cash payment {} voided. Invoice {} reverted to {:?} and active period adjusted {} → {}.{}",
            result.payment.payment_code,
            result.invoice.invoice_number,
            result.invoice.status,
            result.old_next_billing_date,
            result.new_next_billing_date,
            isolate_note,
        ),
    )?;

    Ok(Redirect::back())
}
