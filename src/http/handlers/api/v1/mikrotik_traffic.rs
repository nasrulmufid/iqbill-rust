use laravel::prelude::*;

use crate::models::MikrotikRouter;
use crate::services::mikrotik;

#[laravel::query]
pub struct MobileTrafficQuery {
    pub router_id: i64,
    pub username: String,
}

pub async fn show(Query(q): Query<MobileTrafficQuery>) -> laravel::Result<Response> {
    let router = MikrotikRouter::find_or_fail(q.router_id).await?;
    match mikrotik::monitor_traffic(&router, q.username.trim()).await {
        Ok(sample) => Ok(Json(sample).into_response()),
        Err(e) => Ok(Json(serde_json::json!({ "error": e })).with_status(502)),
    }
}
