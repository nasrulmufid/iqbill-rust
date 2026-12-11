use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::ValidRequest;

use crate::actions::billing;
use crate::models::{Subscription, User};

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateActivePeriodForm {
    pub next_billing_date: Date,
    pub reason: Option<String>,
}

pub async fn update(
    Authenticated(actor): Authenticated<User>,
    subscription: Subscription,
    form: ValidRequest<UpdateActivePeriodForm>,
) -> laravel::Result<Redirect> {
    let ip = form.request().ip().to_string();
    let result = billing::update_active_period(
        &subscription,
        form.next_billing_date,
        Some(&actor),
        Some(&ip),
        form.reason.as_deref(),
    )
    .await?;

    if result.auto_restored {
        inertia::flash(
            "toast",
            format!(
                "Active period updated to {} and isolated service queued for restoration.",
                result.new_date
            ),
        )?;
    } else if result.changed {
        inertia::flash(
            "toast",
            format!("Active period updated to {}.", result.new_date),
        )?;
    } else {
        inertia::flash("toast", "Active period unchanged.")?;
    }

    Ok(Redirect::back())
}
