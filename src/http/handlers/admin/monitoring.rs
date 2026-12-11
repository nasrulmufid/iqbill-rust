use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::queue;

use crate::jobs::QueueWorkerHeartbeatJob;
use crate::services::system_health;

pub async fn index() -> laravel::Result<Page> {
    let snapshot = system_health::health_snapshot().await?;

    Ok(inertia::render(
        "Admin/Monitoring/Index",
        props! { snapshot },
    ))
}

pub async fn ping_worker() -> laravel::Result<Redirect> {
    queue::dispatch(QueueWorkerHeartbeatJob).await?;

    inertia::flash("toast", "Queue worker heartbeat ping dispatched.")?;
    Ok(Redirect::back())
}

pub async fn flush_failed_jobs() -> laravel::Result<Redirect> {
    let count = db::table("failed_jobs").delete().await?;

    inertia::flash("toast", format!("Cleared {count} failed job record(s)."))?;
    Ok(Redirect::back())
}
