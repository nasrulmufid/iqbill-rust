use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};
use serde_json::json;

use crate::actions::billing;
use crate::models::{AuditLog, MikrotikRouter, Subscription, SubscriptionStatus, User};
use crate::services::mikrotik;

fn default_true() -> bool {
    true
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdatePppoeCredentialsForm {
    #[validate(required, max_length(80))]
    pub service_username: String,
    #[validate(max_length(120))]
    pub service_password: Option<String>,
    #[validate(max_length(64))]
    pub static_ip_address: Option<String>,
    #[serde(default = "default_true")]
    pub sync_to_mikrotik: bool,
}

pub async fn update(
    Authenticated(actor): Authenticated<User>,
    mut subscription: Subscription,
    form: ValidRequest<UpdatePppoeCredentialsForm>,
) -> laravel::Result<Redirect> {
    let ip = form.request().ip().to_string();
    let new_username = form.service_username.trim().to_string();
    if new_username.is_empty() {
        invalid!(service_username => "Username PPPoE wajib diisi.");
    }

    let dup = Subscription::query()
        .filter(
            Subscription::service_username.eq(&new_username) & Subscription::id.ne(subscription.id),
        )
        .exists()
        .await?;
    if dup {
        invalid!(service_username => "Username PPPoE sudah dipakai pelanggan lain.");
    }

    let validated_ip = billing::assert_static_ip_available(
        form.static_ip_address.as_deref(),
        Some(subscription.id),
    )
    .await?;

    let new_password = form
        .service_password
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let old_username = subscription.service_username.clone();
    let old_ip = subscription.static_ip_address.clone();
    let password_changed = new_password.is_some();
    let sync_action = if subscription.status == SubscriptionStatus::Isolated {
        "isolate"
    } else {
        "sync_secret"
    };

    update!(subscription {
        service_username: new_username.clone(),
        static_ip_address: validated_ip.clone(),
        mikrotik_sync_status: "pending",
        mikrotik_pending_action: Some(sync_action.to_string()),
    })
    .await?;

    if let Some(pwd) = new_password {
        update!(subscription {
            service_password_encrypted: pwd.as_str(),
        })
        .await?;
    }

    let _ = create!(AuditLog {
        user_id: Some(actor.id),
        action: "subscription.pppoe_credentials_updated",
        auditable_type: "Subscription",
        auditable_id: subscription.id,
        old_values: Some(json!({
            "service_username": old_username,
            "static_ip_address": old_ip,
        })),
        new_values: Some(json!({
            "service_username": new_username,
            "static_ip_address": validated_ip,
            "password_changed": password_changed,
            "sync_to_mikrotik": form.sync_to_mikrotik,
        })),
        ip_address: Some(ip),
        created_at: Some(laravel::now()),
    })
    .await;

    if form.sync_to_mikrotik {
        if old_username != new_username
            && let Ok(router) = MikrotikRouter::find_or_fail(subscription.mikrotik_router_id).await
        {
            let _ = mikrotik::rename_secret_if_exists(&router, &old_username, &new_username).await;
        }

        let (ok, sync_msg) =
            mikrotik::provision_subscription(&mut subscription, sync_action, "manual_noc").await?;
        if ok {
            inertia::flash(
                "toast",
                format!(
                    "Akun PPPoE '{new_username}' berhasil diperbarui dan disinkronkan ke MikroTik."
                ),
            )?;
        } else {
            inertia::flash(
                "toast",
                format!(
                    "Akun PPPoE '{new_username}' tersimpan di database, namun sinkronisasi MikroTik tertunda: {sync_msg}"
                ),
            )?;
        }
    } else {
        inertia::flash(
            "toast",
            format!(
                "Akun PPPoE '{new_username}' berhasil diperbarui di database (menunggu sinkronisasi MikroTik)."
            ),
        )?;
    }

    Ok(Redirect::back())
}
