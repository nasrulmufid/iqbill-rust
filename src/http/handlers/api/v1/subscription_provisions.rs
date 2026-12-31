use laravel::prelude::*;

use crate::models::Subscription;
use crate::services::mikrotik;

fn default_provision_action() -> String {
    "sync_secret".to_string()
}

#[laravel::input]
#[validate(authenticated)]
pub struct MobileProvisionInput {
    #[serde(default = "default_provision_action")]
    #[validate(one_of("sync_secret", "isolate", "restore", "update_profile"))]
    pub action: String,
}

pub async fn store(
    mut subscription: Subscription,
    Valid(form): Valid<MobileProvisionInput>,
) -> laravel::Result<Response> {
    let (ok, message) = mikrotik::provision_subscription(&mut subscription, &form.action, "mobile_noc").await?;

    let status = if ok { 200 } else { 502 };
    Ok(Json(serde_json::json!({
        "ok": ok,
        "message": message,
        "subscription": {
            "id": subscription.id,
            "status": subscription.status,
            "mikrotik_sync_status": subscription.mikrotik_sync_status,
        }
    }))
    .with_status(status))
}
