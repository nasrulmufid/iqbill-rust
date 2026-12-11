use laravel::auth::Authenticated;
use laravel::http::{Download, UploadedFile};
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use serde::Serialize;

use crate::models::{AuditLog, CompanySetting, SystemBackup, User};
use crate::services::system_backup;

#[laravel::input]
#[validate(authenticated)]
pub struct CreateSystemBackupForm {
    #[validate(required, one_of("full", "database", "config"))]
    pub scope: String,
    pub passphrase: Option<String>,
    pub notes: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateBackupScheduleForm {
    #[serde(default)]
    pub auto_backup_enabled: bool,
    #[validate(required, one_of("full", "database", "config"))]
    pub auto_backup_scope: String,
    #[validate(required, one_of("daily", "weekly", "monthly"))]
    pub auto_backup_schedule: String,
    #[validate(required, max_length(5))]
    pub auto_backup_time: String,
    #[validate(min_value(1), max_value(7))]
    pub auto_backup_day_of_week: i16,
    #[validate(min_value(1), max_value(28))]
    pub auto_backup_day_of_month: i16,
    #[validate(min_value(1), max_value(60))]
    pub auto_backup_retention_count: i16,
    pub auto_backup_passphrase: Option<String>,
    #[serde(default)]
    pub auto_backup_send_telegram: bool,
    pub auto_backup_telegram_chat_id: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct RestoreStoredForm {
    pub passphrase: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct RestoreUploadForm {
    #[validate(required, extensions("iqb", "json"), max_kilobytes(20480))]
    pub file: UploadedFile,
    pub passphrase: Option<String>,
}

#[derive(Serialize)]
struct SystemBackupRow {
    id: i64,
    scope: String,
    trigger_source: String,
    filename: String,
    file_size_bytes: i64,
    checksum_sha256: String,
    encryption_cipher: String,
    tables_count: i32,
    records_count: i64,
    notes: Option<String>,
    telegram_sent_at: Option<String>,
    created_at: Option<String>,
}

pub async fn index() -> laravel::Result<Page> {
    let settings = CompanySetting::current().await?;
    let backups: Vec<SystemBackupRow> = SystemBackup::query()
        .order_by(SystemBackup::id.desc())
        .limit(50)
        .get()
        .await?
        .into_iter()
        .map(|b| SystemBackupRow {
            id: b.id,
            scope: b.scope,
            trigger_source: b.trigger_source,
            filename: b.filename,
            file_size_bytes: b.file_size_bytes,
            checksum_sha256: b.checksum_sha256,
            encryption_cipher: b.encryption_cipher,
            tables_count: b.tables_count,
            records_count: b.records_count,
            notes: b.notes,
            telegram_sent_at: b.telegram_sent_at.map(|t| t.to_string()),
            created_at: b.created_at.map(|t| t.to_string()),
        })
        .collect();

    let total_size_bytes: i64 = backups.iter().map(|b| b.file_size_bytes).sum();
    let backup_audits: Vec<serde_json::Value> = AuditLog::query()
        .filter(AuditLog::auditable_type.eq("SystemBackup"))
        .order_by(AuditLog::id.desc())
        .limit(20)
        .get()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|a| {
            serde_json::json!({
                "id": a.id,
                "action": a.action,
                "new_values": a.new_values,
                "created_at": a.created_at.map(|t| t.to_string()),
            })
        })
        .collect();

    Ok(inertia::render(
        "Admin/SystemBackups/Index",
        props! {
            backups,
            storage_stats => serde_json::json!({
                "total_count": backups.len(),
                "total_size_bytes": total_size_bytes,
            }),
            backup_audits,
            schedule => serde_json::json!({
                "auto_backup_enabled": settings.auto_backup_enabled,
                "auto_backup_scope": settings.auto_backup_scope,
                "auto_backup_schedule": settings.auto_backup_schedule,
                "auto_backup_time": settings.auto_backup_time,
                "auto_backup_day_of_week": settings.auto_backup_day_of_week,
                "auto_backup_day_of_month": settings.auto_backup_day_of_month,
                "auto_backup_retention_count": settings.auto_backup_retention_count,
                "has_passphrase": settings.auto_backup_passphrase_encrypted.is_some(),
                "auto_backup_send_telegram": settings.auto_backup_send_telegram,
                "auto_backup_telegram_chat_id": settings.auto_backup_telegram_chat_id,
                "auto_backup_last_run_at": settings.auto_backup_last_run_at.map(|t| t.to_string()),
                "auto_backup_last_status": settings.auto_backup_last_status,
                "auto_backup_last_error": settings.auto_backup_last_error,
            }),
        },
    ))
}

pub async fn store(
    Authenticated(actor): Authenticated<User>,
    Valid(form): Valid<CreateSystemBackupForm>,
) -> laravel::Result<Redirect> {
    let backup = system_backup::create_backup(
        &form.scope,
        "manual",
        form.passphrase.as_deref(),
        form.notes.as_deref(),
        Some(&actor),
    )
    .await?;

    inertia::flash(
        "toast",
        format!(
            "Encrypted backup '{}' created ({} records).",
            backup.filename, backup.records_count
        ),
    )?;
    Ok(redirect!(index))
}

pub async fn update_schedule(
    Valid(form): Valid<UpdateBackupScheduleForm>,
) -> laravel::Result<Redirect> {
    let mut settings = CompanySetting::current().await?;

    let clean_chat = form
        .auto_backup_telegram_chat_id
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    update!(settings {
        auto_backup_enabled: form.auto_backup_enabled,
        auto_backup_scope: form.auto_backup_scope.trim(),
        auto_backup_schedule: form.auto_backup_schedule.trim(),
        auto_backup_time: form.auto_backup_time.trim(),
        auto_backup_day_of_week: form.auto_backup_day_of_week,
        auto_backup_day_of_month: form.auto_backup_day_of_month,
        auto_backup_retention_count: form.auto_backup_retention_count,
        auto_backup_send_telegram: form.auto_backup_send_telegram,
        auto_backup_telegram_chat_id: clean_chat,
    })
    .await?;

    if let Some(pw) = form
        .auto_backup_passphrase
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        update!(settings {
            auto_backup_passphrase_encrypted: Some(pw),
        })
        .await?;
    }

    inertia::flash("toast", "Auto-backup schedule saved.")?;
    Ok(redirect!(index))
}

pub async fn run_now() -> laravel::Result<Redirect> {
    let (ok, message) = system_backup::run_scheduled_backup_if_due(true).await?;
    if ok {
        inertia::flash("toast", message)?;
    } else {
        inertia::flash("error", message)?;
    }
    Ok(redirect!(index))
}

pub async fn download(system_backup: SystemBackup) -> laravel::Result<Response> {
    if !system_backup.file_path.starts_with("storage/app/system-backups/")
        || system_backup.file_path.contains("..")
    {
        return Err(laravel::abort_with(403, "Invalid backup file path."));
    }
    let bytes = tokio::fs::read(&system_backup.file_path)
        .await
        .map_err(|_| laravel::abort_with(404, "System backup archive not found."))?;

    Ok(Download::new(system_backup.filename, bytes)
        .into_response()
        .with_header("Cache-Control", "no-store, private"))
}

pub async fn send_telegram(mut system_backup: SystemBackup) -> laravel::Result<Redirect> {
    let (ok, message) = system_backup::send_backup_to_telegram(&mut system_backup, None).await?;
    if ok {
        inertia::flash("toast", message)?;
    } else {
        inertia::flash("error", message)?;
    }
    Ok(redirect!(index))
}

pub async fn restore_stored(
    Authenticated(actor): Authenticated<User>,
    system_backup: SystemBackup,
    Valid(form): Valid<RestoreStoredForm>,
) -> laravel::Result<Redirect> {
    let bytes = match tokio::fs::read(&system_backup.file_path).await {
        Ok(b) => b,
        Err(e) => {
            inertia::flash("error", format!("Backup file unreadable: {e}"))?;
            return Ok(Redirect::back());
        }
    };

    match system_backup::restore_from_bytes(&bytes, form.passphrase.as_deref(), Some(&actor)).await
    {
        Ok(summary) => {
            inertia::flash(
                "toast",
                format!(
                    "Restore verified & applied (scope: {}, templates: {}, snapshot records: {}).",
                    summary.scope, summary.templates_restored, summary.snapshot_records
                ),
            )?;
        }
        Err(err) => {
            inertia::flash("error", err)?;
        }
    }

    Ok(redirect!(index))
}

pub async fn restore_upload(
    Authenticated(actor): Authenticated<User>,
    Valid(form): Valid<RestoreUploadForm>,
) -> laravel::Result<Redirect> {
    let bytes = form.file.bytes().await?;
    match system_backup::restore_from_bytes(&bytes, form.passphrase.as_deref(), Some(&actor)).await
    {
        Ok(summary) => {
            inertia::flash(
                "toast",
                format!(
                    "Uploaded backup restored (scope: {}, templates: {}, snapshot records: {}).",
                    summary.scope, summary.templates_restored, summary.snapshot_records
                ),
            )?;
        }
        Err(err) => {
            inertia::flash("error", err)?;
        }
    }

    Ok(redirect!(index))
}

pub async fn destroy(system_backup: SystemBackup) -> laravel::Result<Redirect> {
    let name = system_backup.filename.clone();
    let _ = tokio::fs::remove_file(&system_backup.file_path).await;
    system_backup.delete().await?;

    inertia::flash("toast", format!("System backup '{name}' deleted."))?;
    Ok(redirect!(index))
}
