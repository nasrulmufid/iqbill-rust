use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};

use crate::actions::billing;
use crate::http::handlers::admin::customers;
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct BulkActivePeriodForm {
    #[validate(required, one_of("all_active", "selected"))]
    pub target_scope: String,
    #[serde(default)]
    pub customer_ids: Vec<i64>,
    #[validate(min_value(-365), max_value(365))]
    pub delta_days: i64,
    pub reason: Option<String>,
}

pub async fn store(
    Authenticated(actor): Authenticated<User>,
    form: ValidRequest<BulkActivePeriodForm>,
) -> laravel::Result<Redirect> {
    if form.delta_days == 0 {
        invalid!(delta_days => "Adjustment days cannot be zero.");
    }

    if form.target_scope == "selected" && form.customer_ids.is_empty() {
        invalid!(customer_ids => "Select at least one customer for targeted adjustment.");
    }

    let ip = form.request().ip().to_string();
    let result = billing::bulk_adjust_active_period(
        &form.target_scope,
        &form.customer_ids,
        form.delta_days,
        Some(&actor),
        Some(&ip),
        form.reason.as_deref(),
    )
    .await?;

    inertia::flash(
        "toast",
        format!(
            "Bulk active period updated: {} active subscription(s) across {} customer(s) adjusted by {:+} day(s).",
            result.updated_count, result.updated_customer_count, form.delta_days
        ),
    )?;

    Ok(redirect!(customers::index))
}
