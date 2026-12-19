use laravel::inertia;
use laravel::prelude::*;

use crate::models::{MikrotikRouter, Subscription};
use crate::services::mikrotik;

pub async fn test_connection(mut router: MikrotikRouter) -> laravel::Result<Redirect> {
    let (ok, message) = mikrotik::test_connection(&mut router).await?;
    if ok {
        inertia::flash("toast", message)?;
    } else {
        inertia::flash("error", message)?;
    }
    Ok(Redirect::back())
}

pub async fn setup_firewall(mut router: MikrotikRouter) -> laravel::Result<Redirect> {
    let (ok, message) = mikrotik::setup_default_firewall(&mut router).await?;
    if ok {
        inertia::flash("toast", message)?;
    } else {
        inertia::flash("error", message)?;
    }
    Ok(Redirect::back())
}

pub async fn sync_from_db(router: MikrotikRouter) -> laravel::Result<Redirect> {
    let active_packages = crate::models::Package::query()
        .filter(crate::models::Package::is_active.eq(true))
        .get()
        .await?;

    let mut profiles_synced = 0usize;
    let mut first_error: Option<String> = None;
    for pkg in &active_packages {
        let allowed = crate::actions::billing::assert_router_allowed(pkg.id, router.id)
            .await
            .is_ok();
        if !allowed {
            continue;
        }
        match mikrotik::ensure_profile_synced(&router, pkg).await {
            Ok(_) => profiles_synced += 1,
            Err(err) if first_error.is_none() => first_error = Some(err),
            Err(_) => {}
        }
    }

    let subs = Subscription::query()
        .filter(Subscription::mikrotik_router_id.eq(router.id))
        .get()
        .await?;

    let mut ok_count = 0usize;
    let mut fail_count = 0usize;
    for mut sub in subs {
        let action = if sub.status == crate::models::SubscriptionStatus::Isolated {
            "isolate"
        } else {
            "sync_secret"
        };
        let (ok, msg) = mikrotik::provision_subscription(&mut sub, action, "manual_noc").await?;
        if ok {
            ok_count += 1;
        } else {
            fail_count += 1;
            if first_error.is_none() {
                first_error = Some(msg);
            }
        }
    }

    if fail_count > 0 {
        inertia::flash(
            "error",
            format!(
                "Router {} sync finished with errors: {profiles_synced} profile(s), {ok_count} secret(s) synced, {fail_count} failed. {}",
                router.name,
                first_error.unwrap_or_default()
            ),
        )?;
    } else {
        inertia::flash(
            "toast",
            format!(
                "Router {} sync complete: {profiles_synced} profile(s) & {ok_count} secret(s) synced.",
                router.name
            ),
        )?;
    }
    Ok(Redirect::back())
}

pub async fn reconcile_all() -> laravel::Result<Redirect> {
    let (synced, failed) = mikrotik::reconcile_pending(None).await?;
    inertia::flash(
        "toast",
        format!("Reconciliation finished: {synced} synced, {failed} still pending."),
    )?;
    Ok(Redirect::back())
}

pub async fn reconcile_router(router: MikrotikRouter) -> laravel::Result<Redirect> {
    let (synced, failed) = mikrotik::reconcile_pending(Some(router.id)).await?;
    inertia::flash(
        "toast",
        format!(
            "Router {} reconciliation: {synced} synced, {failed} still pending.",
            router.name
        ),
    )?;
    Ok(Redirect::back())
}

fn default_provision_action() -> String {
    "sync_secret".to_string()
}

#[laravel::input]
#[validate(authenticated)]
pub struct ProvisionActionForm {
    #[serde(default = "default_provision_action")]
    #[validate(one_of("sync_secret", "isolate", "restore", "update_profile"))]
    pub action: String,
}

pub async fn provision_subscription(
    mut subscription: Subscription,
    Valid(form): Valid<ProvisionActionForm>,
) -> laravel::Result<Redirect> {
    let (ok, message) =
        mikrotik::provision_subscription(&mut subscription, &form.action, "manual_noc").await?;
    if ok {
        inertia::flash("toast", message)?;
    } else {
        inertia::flash("error", message)?;
    }
    Ok(Redirect::back())
}

pub async fn sync_ips_from_mikrotik(router: MikrotikRouter) -> laravel::Result<Redirect> {
    let (ok, message) = mikrotik::sync_ips_from_mikrotik(&router).await?;
    if ok {
        inertia::flash("toast", message)?;
    } else {
        inertia::flash("error", message)?;
    }
    Ok(Redirect::back())
}

pub async fn sync_subscription_ip(mut subscription: Subscription) -> laravel::Result<Redirect> {
    let (ok, message) = mikrotik::sync_subscription_ip_from_mikrotik(&mut subscription).await?;
    if ok {
        inertia::flash("toast", message)?;
    } else {
        inertia::flash("error", message)?;
    }
    Ok(Redirect::back())
}

pub async fn reconcile_subscription(mut subscription: Subscription) -> laravel::Result<Redirect> {
    let action = subscription
        .mikrotik_pending_action
        .clone()
        .unwrap_or_else(|| "sync_secret".to_string());
    let (ok, message) =
        mikrotik::provision_subscription(&mut subscription, &action, "manual_noc").await?;
    if ok {
        inertia::flash("toast", message)?;
    } else {
        inertia::flash("error", message)?;
    }
    Ok(Redirect::back())
}
