use laravel::prelude::*;

use crate::models::MikrotikRouter;
use crate::services::mikrotik;

pub async fn store(router: MikrotikRouter) -> laravel::Result<Response> {
    let (synced, failed) = mikrotik::reconcile_pending(Some(router.id)).await?;

    Ok(Json(serde_json::json!({
        "ok": failed == 0,
        "router_id": router.id,
        "router_name": router.name,
        "synced": synced,
        "failed": failed,
        "message": format!("Router {} reconciliation: {synced} synced, {failed} still pending.", router.name),
    }))
    .into_response())
}
