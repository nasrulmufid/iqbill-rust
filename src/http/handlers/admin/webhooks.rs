use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::models::PaymentWebhookLog;

#[laravel::query]
pub struct WebhookLogFilters {
    pub status: Option<String>,
    #[default = 1]
    #[validate(min_value(1))]
    pub page: u32,
}

#[derive(Serialize)]
struct WebhookLogRow {
    id: i64,
    svix_id: Option<String>,
    external_reference: Option<String>,
    payment_code: Option<String>,
    event_type: String,
    verification_method: String,
    signature_valid: bool,
    http_status_returned: i32,
    processing_status: String,
    error_message: Option<String>,
    created_at: Option<String>,
}

pub async fn index(Query(filters): Query<WebhookLogFilters>) -> laravel::Result<Page> {
    let status_filter = filters.status.unwrap_or_default().trim().to_string();

    let mut logs = PaymentWebhookLog::query()
        .order_by(PaymentWebhookLog::id.desc())
        .get()
        .await?;

    if !status_filter.is_empty() {
        logs.retain(|l| l.processing_status == status_filter);
    }

    let total = logs.len();
    let per_page: usize = 25;
    let last_page = total.div_ceil(per_page).max(1);
    let page = (filters.page as usize).clamp(1, last_page);
    let start = (page - 1) * per_page;

    let rows: Vec<WebhookLogRow> = logs
        .into_iter()
        .skip(start)
        .take(per_page)
        .map(|l| WebhookLogRow {
            id: l.id,
            svix_id: l.svix_id,
            external_reference: l.external_reference,
            payment_code: l.payment_code,
            event_type: l.event_type,
            verification_method: l.verification_method,
            signature_valid: l.signature_valid,
            http_status_returned: l.http_status_returned,
            processing_status: l.processing_status,
            error_message: l.error_message,
            created_at: l.created_at.map(|t| t.to_string()),
        })
        .collect();

    Ok(inertia::render(
        "Admin/Webhooks/Index",
        props! {
            logs => rows,
            pagination => serde_json::json!({
                "total": total,
                "per_page": per_page,
                "current_page": page,
                "last_page": last_page,
            }),
            status => status_filter,
        },
    ))
}
