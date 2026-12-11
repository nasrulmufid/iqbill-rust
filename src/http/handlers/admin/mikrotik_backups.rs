use std::collections::HashMap;

use laravel::auth::Authenticated;
use laravel::crypt;
use laravel::http::Download;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::models::{MikrotikBackup, MikrotikRouter, User};
use crate::services::mikrotik;

#[laravel::input]
#[validate(authenticated)]
pub struct CreateRouterBackupForm {
    pub mikrotik_router_id: i64,
    pub notes: Option<String>,
}

#[derive(Serialize)]
struct BackupRow {
    id: i64,
    router_name: String,
    backup_type: String,
    filename: String,
    file_size_bytes: i64,
    notes: Option<String>,
    created_at: Option<String>,
}

#[derive(Serialize)]
struct RouterOption {
    id: i64,
    name: String,
    host: String,
}

pub async fn index() -> laravel::Result<Page> {
    let routers = MikrotikRouter::query()
        .order_by(MikrotikRouter::name.asc())
        .get()
        .await?;
    let router_map: HashMap<i64, String> = routers
        .iter()
        .map(|r| (r.id, r.name.clone()))
        .collect();

    let backups: Vec<BackupRow> = MikrotikBackup::query()
        .order_by(MikrotikBackup::id.desc())
        .limit(50)
        .get()
        .await?
        .into_iter()
        .map(|b| BackupRow {
            id: b.id,
            router_name: router_map
                .get(&b.mikrotik_router_id)
                .cloned()
                .unwrap_or_else(|| "-".to_string()),
            backup_type: b.backup_type,
            filename: b.filename,
            file_size_bytes: b.file_size_bytes,
            notes: b.notes,
            created_at: b.created_at.map(|t| t.to_string()),
        })
        .collect();

    let router_options: Vec<RouterOption> = routers
        .into_iter()
        .map(|r| RouterOption {
            id: r.id,
            name: r.name,
            host: r.host,
        })
        .collect();

    Ok(inertia::render(
        "Admin/Mikrotik/Backups",
        props! { backups, routers => router_options },
    ))
}

pub async fn store(
    Authenticated(actor): Authenticated<User>,
    Valid(form): Valid<CreateRouterBackupForm>,
) -> laravel::Result<Redirect> {
    let router = MikrotikRouter::find_or_fail(form.mikrotik_router_id).await?;
    let backup =
        mikrotik::create_router_backup(&router, form.notes.as_deref(), Some(&actor)).await?;

    inertia::flash(
        "toast",
        format!("MikroTik backup '{}' created.", backup.filename),
    )?;
    Ok(redirect!(index))
}

pub async fn download(backup: MikrotikBackup) -> laravel::Result<Response> {
    if !backup.file_path.starts_with("storage/app/mikrotik-backups/")
        || backup.file_path.contains("..")
    {
        return Err(laravel::abort_with(403, "Invalid backup file path."));
    }
    let raw = tokio::fs::read(&backup.file_path)
        .await
        .map_err(|_| laravel::abort_with(404, "Backup file not found."))?;
    let bytes = if let Ok(text) = std::str::from_utf8(&raw)
        && let Some(cipher) = text.strip_prefix("IQBILL-ENC-V1:")
    {
        crypt::decrypt_string(cipher)?.into_bytes()
    } else {
        raw
    };

    Ok(Download::new(backup.filename, bytes)
        .into_response()
        .with_header("Cache-Control", "no-store, private"))
}

pub async fn destroy(backup: MikrotikBackup) -> laravel::Result<Redirect> {
    let _ = tokio::fs::remove_file(&backup.file_path).await;
    backup.delete().await?;
    inertia::flash("toast", "MikroTik backup deleted.")?;
    Ok(redirect!(index))
}
