use laravel::cache;
use laravel::db;
use laravel::prelude::*;
use serde_json::json;

use crate::services::system_health;

pub async fn show() -> impl IntoResponse {
    let db_ok = db::table("users").exists().await.is_ok();
    let cache_ok = cache::put("iqbill:health:probe", "ok", 1.minute())
        .await
        .is_ok();

    let all_ok = db_ok && cache_ok;
    let status = if all_ok { "ok" } else { "degraded" };
    let code = if all_ok { 200 } else { 503 };

    Json(json!({
        "status": status,
        "database": if db_ok { "connected" } else { "error" },
        "cache": if cache_ok { "ok" } else { "error" },
        "timestamp": laravel::now().to_string(),
    }))
    .with_status(code)
}

pub async fn metrics() -> laravel::Result<Json<system_health::SystemHealthSnapshot>> {
    let snapshot = system_health::health_snapshot().await?;
    Ok(Json(snapshot))
}
