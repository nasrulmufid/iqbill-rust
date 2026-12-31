use laravel::prelude::*;
use serde::Serialize;

use crate::models::MikrotikRouter;
use crate::services::mikrotik;

#[laravel::query]
pub struct MobilePppoeQuery {
    pub router_id: Option<i64>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct MobileDisconnectSessionInput {
    pub router_id: i64,
    #[validate(required)]
    pub session_id: String,
}

#[derive(Serialize)]
struct MobileRouterItem {
    id: i64,
    name: String,
    host: String,
    ros_version_type: String,
    is_reachable: bool,
    last_checked_at: Option<String>,
}

pub async fn index(Query(q): Query<MobilePppoeQuery>) -> laravel::Result<Response> {
    let routers = MikrotikRouter::query()
        .filter(MikrotikRouter::is_active.eq(true))
        .order_by(MikrotikRouter::name.asc())
        .get()
        .await?;

    let selected = q
        .router_id
        .and_then(|id| routers.iter().find(|r| r.id == id))
        .or_else(|| routers.first());

    let mut active_sessions = Vec::new();
    let mut secrets = Vec::new();
    let mut profiles = Vec::new();
    let mut error_message: Option<String> = None;

    if let Some(router) = selected {
        match mikrotik::list_pppoe(router).await {
            Ok((act, sec)) => {
                active_sessions = act;
                secrets = sec;
            }
            Err(e) => {
                error_message = Some(e);
            }
        }
        if let Ok(profs) = mikrotik::list_profiles(router).await {
            profiles = profs;
        }
    }

    let router_items: Vec<MobileRouterItem> = routers
        .iter()
        .map(|r| MobileRouterItem {
            id: r.id,
            name: r.name.clone(),
            host: r.host.clone(),
            ros_version_type: r.ros_version_type.clone(),
            is_reachable: r.is_reachable,
            last_checked_at: r.last_health_check_at.map(|t| t.to_string()),
        })
        .collect();

    Ok(Json(serde_json::json!({
        "routers": router_items,
        "selected_router_id": selected.map(|r| r.id),
        "active_sessions": active_sessions,
        "secrets": secrets,
        "profiles": profiles,
        "error_message": error_message,
    }))
    .into_response())
}

pub async fn destroy(Valid(form): Valid<MobileDisconnectSessionInput>) -> laravel::Result<Response> {
    let router = MikrotikRouter::find_or_fail(form.router_id).await?;
    match mikrotik::disconnect_session(&router, &form.session_id).await {
        Ok(()) => Ok(Json(serde_json::json!({
            "ok": true,
            "message": "PPPoE session disconnected."
        }))
        .into_response()),
        Err(e) => Ok(Json(serde_json::json!({
            "ok": false,
            "message": format!("Failed disconnecting session: {e}")
        }))
        .with_status(502)),
    }
}
