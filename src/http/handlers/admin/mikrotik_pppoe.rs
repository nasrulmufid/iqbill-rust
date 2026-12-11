use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::models::MikrotikRouter;
use crate::services::mikrotik;

#[laravel::query]
pub struct PppoeManagerQuery {
    pub router_id: Option<i64>,
}

#[laravel::query]
pub struct TrafficQuery {
    pub router_id: i64,
    pub username: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct DisconnectSessionForm {
    pub router_id: i64,
    #[validate(required)]
    pub session_id: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct CreateSecretForm {
    pub router_id: i64,
    #[validate(required, max_length(80))]
    pub name: String,
    #[validate(required, max_length(120))]
    pub password: String,
    #[validate(required, max_length(80))]
    pub profile: String,
    pub comment: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct ToggleSecretForm {
    pub router_id: i64,
    #[validate(required)]
    pub secret_id: String,
    pub disabled: bool,
}

#[laravel::input]
#[validate(authenticated)]
pub struct DeleteMikrotikItemForm {
    pub router_id: i64,
    #[validate(required)]
    pub item_id: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct CreateProfileForm {
    pub router_id: i64,
    #[validate(required, max_length(80))]
    pub name: String,
    pub local_address: Option<String>,
    pub remote_address: Option<String>,
    pub rate_limit: Option<String>,
}

#[derive(Serialize)]
struct RouterOption {
    id: i64,
    name: String,
    host: String,
    ros_version_type: String,
}

pub async fn index(Query(q): Query<PppoeManagerQuery>) -> laravel::Result<Page> {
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

    let router_options: Vec<RouterOption> = routers
        .iter()
        .map(|r| RouterOption {
            id: r.id,
            name: r.name.clone(),
            host: r.host.clone(),
            ros_version_type: r.ros_version_type.clone(),
        })
        .collect();

    Ok(inertia::render(
        "Admin/Mikrotik/Pppoe",
        props! {
            routers => router_options,
            selected_router_id => selected.map(|r| r.id),
            active_sessions,
            secrets,
            profiles,
            error_message,
        },
    ))
}

pub async fn disconnect(Valid(form): Valid<DisconnectSessionForm>) -> laravel::Result<Redirect> {
    let router = MikrotikRouter::find_or_fail(form.router_id).await?;
    match mikrotik::disconnect_session(&router, &form.session_id).await {
        Ok(()) => inertia::flash("toast", "PPPoE session disconnected.")?,
        Err(e) => inertia::flash("error", format!("Failed disconnecting session: {e}"))?,
    }
    Ok(Redirect::back())
}

pub async fn store_secret(Valid(form): Valid<CreateSecretForm>) -> laravel::Result<Redirect> {
    let router = MikrotikRouter::find_or_fail(form.router_id).await?;
    match mikrotik::create_secret(
        &router,
        form.name.trim(),
        &form.password,
        form.profile.trim(),
        form.comment.as_deref(),
    )
    .await
    {
        Ok(()) => inertia::flash("toast", format!("PPPoE secret '{}' created.", form.name.trim()))?,
        Err(e) => inertia::flash("error", format!("Failed creating PPPoE secret: {e}"))?,
    }
    Ok(Redirect::back())
}

pub async fn toggle_secret(Valid(form): Valid<ToggleSecretForm>) -> laravel::Result<Redirect> {
    let router = MikrotikRouter::find_or_fail(form.router_id).await?;
    match mikrotik::toggle_secret(&router, &form.secret_id, form.disabled).await {
        Ok(()) => inertia::flash(
            "toast",
            if form.disabled {
                "PPPoE secret disabled."
            } else {
                "PPPoE secret enabled."
            },
        )?,
        Err(e) => inertia::flash("error", format!("Failed updating PPPoE secret: {e}"))?,
    }
    Ok(Redirect::back())
}

pub async fn destroy_secret(Valid(form): Valid<DeleteMikrotikItemForm>) -> laravel::Result<Redirect> {
    let router = MikrotikRouter::find_or_fail(form.router_id).await?;
    match mikrotik::delete_secret(&router, &form.item_id).await {
        Ok(()) => inertia::flash("toast", "PPPoE secret deleted.")?,
        Err(e) => inertia::flash("error", format!("Failed deleting PPPoE secret: {e}"))?,
    }
    Ok(Redirect::back())
}

pub async fn store_profile(Valid(form): Valid<CreateProfileForm>) -> laravel::Result<Redirect> {
    let router = MikrotikRouter::find_or_fail(form.router_id).await?;
    match mikrotik::create_profile(
        &router,
        form.name.trim(),
        form.local_address.as_deref(),
        form.remote_address.as_deref(),
        form.rate_limit.as_deref(),
    )
    .await
    {
        Ok(()) => inertia::flash("toast", format!("PPPoE profile '{}' created.", form.name.trim()))?,
        Err(e) => inertia::flash("error", format!("Failed creating PPPoE profile: {e}"))?,
    }
    Ok(Redirect::back())
}

pub async fn destroy_profile(Valid(form): Valid<DeleteMikrotikItemForm>) -> laravel::Result<Redirect> {
    let router = MikrotikRouter::find_or_fail(form.router_id).await?;
    match mikrotik::delete_profile(&router, &form.item_id).await {
        Ok(()) => inertia::flash("toast", "PPPoE profile deleted.")?,
        Err(e) => inertia::flash("error", format!("Failed deleting PPPoE profile: {e}"))?,
    }
    Ok(Redirect::back())
}

pub async fn traffic(Query(q): Query<TrafficQuery>) -> laravel::Result<Response> {
    let router = MikrotikRouter::find_or_fail(q.router_id).await?;
    match mikrotik::monitor_traffic(&router, q.username.trim()).await {
        Ok(sample) => Ok(Json(sample).into_response()),
        Err(e) => Ok(Json(serde_json::json!({ "error": e })).with_status(502)),
    }
}
