pub mod billing;
mod inspire;

use laravel::schedule::{self, Schedule};

use crate::jobs::QueueWorkerHeartbeatJob;
use crate::services::system_health;

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    // 23:59 Asia/Jakarta (WIB, UTC+7) == 16:59 UTC (same-day isolir_day cutoff)
    schedule
        .command("billing:isolate-overdue")
        .daily_at("16:59")
        .without_overlapping();

    // Hourly catch-up for strictly past-due invoices & subscriptions (isolir_date < today WIB)
    schedule
        .command("billing:isolate-overdue")
        .name("billing:isolate-overdue-hourly")
        .hourly()
        .without_overlapping();

    // 07:00 Asia/Jakarta (WIB, UTC+7) == 00:00 UTC
    schedule
        .command("billing:generate-invoices")
        .daily_at("00:00")
        .without_overlapping();

    // 08:30 Asia/Jakarta (WIB, UTC+7) == 01:30 UTC
    schedule
        .command("billing:send-reminders")
        .daily_at("01:30")
        .without_overlapping();

    schedule
        .command("billing:sync-pppoe-usage")
        .every_five_minutes()
        .without_overlapping();

    schedule
        .command("mikrotik:reconcile-pending")
        .every_two_minutes()
        .without_overlapping();

    schedule
        .call(system_health::record_scheduler_heartbeat)
        .name("system:scheduler-heartbeat")
        .every_minute();

    schedule
        .job(QueueWorkerHeartbeatJob)
        .every_five_minutes();

    schedule
        .command("system:auto-backup")
        .every_minute()
        .without_overlapping();
}
