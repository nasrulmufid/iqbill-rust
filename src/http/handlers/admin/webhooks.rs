use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::models::PaymentWebhookLog;

#[laravel::query]
pub struct WebhookLogFilters {
    pub search: Option<String>,
    pub status: Option<String>,
    pub sort: Option<String>,
    pub dir: Option<String>,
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
    let search = filters.search.unwrap_or_default().trim().to_string();
    let status_filter = filters.status.unwrap_or_default().trim().to_string();
    let (sort_key, sort_dir) = crate::http::handlers::parse_sort(
        filters.sort.as_deref(),
        filters.dir.as_deref(),
        &[
            "created_at",
            "event_type",
            "verification_method",
            "http_status",
            "processing_status",
            "error_message",
        ],
    );

    let mut logs = PaymentWebhookLog::query()
        .order_by(PaymentWebhookLog::id.desc())
        .get()
        .await?;

    if !status_filter.is_empty() {
        logs.retain(|l| l.processing_status == status_filter);
    }

    if !search.is_empty() {
        let q = search.to_lowercase();
        logs.retain(|l| {
            l.event_type.to_lowercase().contains(&q)
                || l.verification_method.to_lowercase().contains(&q)
                || l.processing_status.to_lowercase().contains(&q)
                || l.payment_code.as_deref().is_some_and(|v| v.to_lowercase().contains(&q))
                || l.external_reference
                    .as_deref()
                    .is_some_and(|v| v.to_lowercase().contains(&q))
                || l.svix_id.as_deref().is_some_and(|v| v.to_lowercase().contains(&q))
                || l.error_message
                    .as_deref()
                    .is_some_and(|v| v.to_lowercase().contains(&q))
        });
    }

    if !sort_key.is_empty() {
        use crate::http::handlers::{apply_sort_dir, cmp_str_ci};
        logs.sort_by(|a, b| {
            let ord = match sort_key.as_str() {
                "created_at" => a.created_at.cmp(&b.created_at),
                "event_type" => cmp_str_ci(&a.event_type, &b.event_type),
                "verification_method" => cmp_str_ci(&a.verification_method, &b.verification_method)
                    .then_with(|| a.signature_valid.cmp(&b.signature_valid)),
                "http_status" => a.http_status_returned.cmp(&b.http_status_returned),
                "processing_status" => cmp_str_ci(&a.processing_status, &b.processing_status),
                "error_message" => cmp_str_ci(
                    a.error_message.as_deref().unwrap_or(""),
                    b.error_message.as_deref().unwrap_or(""),
                ),
                _ => std::cmp::Ordering::Equal,
            };
            apply_sort_dir(ord, &sort_dir).then_with(|| b.id.cmp(&a.id))
        });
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
            search => search,
            status => status_filter,
            sort => sort_key,
            dir => sort_dir,
        },
    ))
}
