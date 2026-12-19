use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::json;

use crate::console;
use crate::models::{AuditLog, User, UserRole};
use crate::services::mikrotik;

#[laravel::input]
#[validate(authenticated)]
pub struct RunSchedulerForm {
    #[validate(
        required,
        one_of(
            "generate_invoices",
            "send_reminders",
            "resend_all_reminders",
            "isolate_overdue",
            "sync_pppoe_usage",
            "reconcile_mikrotik"
        )
    )]
    pub task: String,
}

pub async fn store(
    Authenticated(actor): Authenticated<User>,
    form: ValidRequest<RunSchedulerForm>,
) -> laravel::Result<Redirect> {
    let task = form.task.as_str();
    let ip = form.request().ip().to_string();

    let is_network_task = matches!(
        task,
        "isolate_overdue" | "sync_pppoe_usage" | "reconcile_mikrotik"
    );
    if is_network_task && !matches!(actor.role, UserRole::SuperAdmin | UserRole::Noc) {
        return Err(laravel::abort_with(
            403,
            "Hanya SuperAdmin atau NOC yang dapat menjalankan scheduler jaringan/isolir.",
        ));
    }

    let message = match task {
        "generate_invoices" => {
            let count = console::billing::generate_due_invoices().await?;
            format!(
                "Scheduler Generate Invoice selesai: {count} tagihan baru diterbitkan dan notifikasi WA dimasukkan ke antrean."
            )
        }
        "send_reminders" => {
            let count = console::billing::send_due_reminders().await?;
            if count == 0 {
                "Scheduler Reminder Hari Ini selesai: tidak ada tagihan yang jatuh pada jadwal H-7/H-3/H-1/Hari Ini/H+1.".to_string()
            } else {
                format!(
                    "Scheduler Reminder Hari Ini selesai: {count} pengingat WhatsApp dimasukkan ke antrean."
                )
            }
        }
        "resend_all_reminders" => {
            let count = console::billing::resend_all_unpaid_reminders().await?;
            if count == 0 {
                "Kirim Ulang Reminder selesai: tidak ada tagihan Unpaid atau Overdue saat ini.".to_string()
            } else {
                format!(
                    "Kirim Ulang Reminder selesai: {count} pengingat WhatsApp untuk semua tagihan belum lunas dimasukkan ke antrean."
                )
            }
        }
        "isolate_overdue" => {
            let count = console::billing::isolate_overdue_subscriptions().await?;
            format!(
                "Scheduler Isolir Jatuh Tempo selesai: {count} pelanggan melewati masa tenggang diisolir."
            )
        }
        "sync_pppoe_usage" => {
            let (synced, errors) = mikrotik::sync_pppoe_usage().await?;
            format!(
                "Sync Pemakaian & IP PPPoE selesai: {synced} sesi aktif tercatat, {errors} router gagal diakses."
            )
        }
        "reconcile_mikrotik" => {
            let (synced, failed) = mikrotik::reconcile_pending(None).await?;
            format!(
                "Reconcile Antrean MikroTik selesai: {synced} tersinkronisasi, {failed} masih pending/gagal."
            )
        }
        _ => return Err(laravel::abort_with(422, "Unknown scheduler task.")),
    };

    let _ = create!(AuditLog {
        user_id: Some(actor.id),
        action: "manual_scheduler_run",
        auditable_type: "Scheduler",
        auditable_id: 0,
        old_values: None::<serde_json::Value>,
        new_values: Some(json!({
            "task": task,
            "result": message,
        })),
        ip_address: Some(ip),
        created_at: Some(laravel::now()),
    })
    .await;

    inertia::flash("toast", message)?;
    Ok(Redirect::back())
}
