use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use hmac::{Hmac, KeyInit, Mac};
use laravel::crypt;
use laravel::model::{create, update};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use crate::models::{
    AuditLog, CompanySetting, Customer, Invoice, MikrotikRouter, NotificationTemplate, Package,
    Payment, Subscription, SystemBackup, Ticket, TicketReply, User,
};
use crate::services::telegram;

type HmacSha256 = Hmac<Sha256>;

const BACKUP_DIR: &str = "storage/app/system-backups";
const BACKUP_FORMAT_VERSION: u32 = 1;

#[derive(Debug, Serialize, Deserialize)]
struct BackupEnvelope {
    format_version: u32,
    scope: String,
    cipher: String,
    checksum_sha256: String,
    passphrase_protected: bool,
    passphrase_mac: Option<String>,
    created_at: String,
    app_version: String,
    ciphertext: String,
}

#[derive(Debug, Serialize)]
pub struct RestoreSummary {
    pub scope: String,
    pub templates_restored: usize,
    pub settings_restored: bool,
    pub snapshot_records: usize,
}

fn sha256_hex(data: &[u8]) -> String {
    let digest = Sha256::digest(data);
    let mut out = String::with_capacity(digest.len() * 2);
    for b in digest {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

fn compute_passphrase_mac(passphrase: &str, ciphertext: &str) -> Result<String, String> {
    let mut mac = HmacSha256::new_from_slice(passphrase.as_bytes())
        .map_err(|e| format!("HMAC initialization failed: {e}"))?;
    mac.update(ciphertext.as_bytes());
    Ok(BASE64.encode(mac.finalize().into_bytes()))
}

pub async fn create_backup(
    scope: &str,
    trigger_source: &str,
    passphrase: Option<&str>,
    notes: Option<&str>,
    actor: Option<&User>,
) -> laravel::Result<SystemBackup> {
    let normalized_scope = match scope {
        "database" | "config" | "full" => scope,
        _ => "full",
    };

    let mut tables = serde_json::Map::new();
    let mut records_count: usize = 0;

    if matches!(normalized_scope, "config" | "full") {
        let settings = CompanySetting::current().await?;
        let mut settings_val = serde_json::to_value(&settings).unwrap_or(Value::Null);
        if let Some(obj) = settings_val.as_object_mut() {
            obj.insert(
                "_secrets".to_string(),
                json!({
                    "sumopod_api_key": settings.sumopod_api_key_encrypted.as_deref().map(String::as_str),
                    "sumopod_signing_secret": settings.sumopod_signing_secret_encrypted.as_deref().map(String::as_str),
                    "sumopod_webhook_token": settings.sumopod_webhook_token_encrypted.as_deref().map(String::as_str),
                    "wa_api_token": settings.wa_api_token_encrypted.as_deref().map(String::as_str),
                    "wa_basic_auth_password": settings.wa_basic_auth_password_encrypted.as_deref().map(String::as_str),
                    "telegram_bot_token": settings.telegram_bot_token_encrypted.as_deref().map(String::as_str),
                    "google_maps_api_key": settings.google_maps_api_key_encrypted.as_deref().map(String::as_str),
                }),
            );
        }
        tables.insert("company_settings".to_string(), json!([settings_val]));
        records_count += 1;

        let templates = NotificationTemplate::query()
            .order_by(NotificationTemplate::id.asc())
            .get()
            .await?;
        records_count += templates.len();
        tables.insert(
            "notification_templates".to_string(),
            serde_json::to_value(&templates).unwrap_or(json!([])),
        );
    }

    if matches!(normalized_scope, "database" | "full") {
        let packages = Package::query().order_by(Package::id.asc()).get().await?;
        records_count += packages.len();
        tables.insert(
            "packages".to_string(),
            serde_json::to_value(&packages).unwrap_or(json!([])),
        );

        let routers = MikrotikRouter::query()
            .order_by(MikrotikRouter::id.asc())
            .get()
            .await?;
        records_count += routers.len();
        tables.insert(
            "mikrotik_routers".to_string(),
            serde_json::to_value(&routers).unwrap_or(json!([])),
        );

        let customers = Customer::query().order_by(Customer::id.asc()).get().await?;
        records_count += customers.len();
        tables.insert(
            "customers".to_string(),
            serde_json::to_value(&customers).unwrap_or(json!([])),
        );

        let subscriptions = Subscription::query()
            .order_by(Subscription::id.asc())
            .get()
            .await?;
        records_count += subscriptions.len();
        tables.insert(
            "subscriptions".to_string(),
            serde_json::to_value(&subscriptions).unwrap_or(json!([])),
        );

        let invoices = Invoice::query().order_by(Invoice::id.asc()).get().await?;
        records_count += invoices.len();
        tables.insert(
            "invoices".to_string(),
            serde_json::to_value(&invoices).unwrap_or(json!([])),
        );

        let payments = Payment::query().order_by(Payment::id.asc()).get().await?;
        records_count += payments.len();
        tables.insert(
            "payments".to_string(),
            serde_json::to_value(&payments).unwrap_or(json!([])),
        );

        let tickets = Ticket::query().order_by(Ticket::id.asc()).get().await?;
        records_count += tickets.len();
        tables.insert(
            "tickets".to_string(),
            serde_json::to_value(&tickets).unwrap_or(json!([])),
        );

        let replies = TicketReply::query()
            .order_by(TicketReply::id.asc())
            .get()
            .await?;
        records_count += replies.len();
        tables.insert(
            "ticket_replies".to_string(),
            serde_json::to_value(&replies).unwrap_or(json!([])),
        );
    }

    let tables_count = tables.len() as i32;
    let payload = json!({
        "format_version": BACKUP_FORMAT_VERSION,
        "scope": normalized_scope,
        "generated_at": laravel::now().to_string(),
        "records_count": records_count,
        "tables": tables,
    });

    let plaintext = serde_json::to_string(&payload)
        .map_err(|e| laravel::abort_with(500, format!("Backup serialization failed: {e}")))?;
    let checksum_sha256 = sha256_hex(plaintext.as_bytes());
    let ciphertext = crypt::encrypt_string(&plaintext)?;

    let clean_pass = passphrase.map(str::trim).filter(|s| !s.is_empty());
    let passphrase_mac = match clean_pass {
        Some(pw) => Some(
            compute_passphrase_mac(pw, &ciphertext)
                .map_err(|e| laravel::abort_with(500, e))?,
        ),
        None => None,
    };

    let app_version = env!("CARGO_PKG_VERSION").to_string();
    let envelope = BackupEnvelope {
        format_version: BACKUP_FORMAT_VERSION,
        scope: normalized_scope.to_string(),
        cipher: "AES-256-AUTHENTICATED".to_string(),
        checksum_sha256: checksum_sha256.clone(),
        passphrase_protected: passphrase_mac.is_some(),
        passphrase_mac,
        created_at: laravel::now().to_string(),
        app_version: app_version.clone(),
        ciphertext,
    };

    let bytes = serde_json::to_vec_pretty(&envelope)
        .map_err(|e| laravel::abort_with(500, format!("Envelope serialization failed: {e}")))?;

    let ts = laravel::now().timestamp().as_second();
    let filename = format!("iqbill-{normalized_scope}-{ts}.iqb");
    let file_path = format!("{BACKUP_DIR}/{filename}");

    tokio::fs::create_dir_all(BACKUP_DIR)
        .await
        .map_err(|e| laravel::abort_with(500, format!("Failed creating backup directory: {e}")))?;
    tokio::fs::write(&file_path, &bytes)
        .await
        .map_err(|e| laravel::abort_with(500, format!("Failed writing backup file: {e}")))?;

    let record = create!(SystemBackup {
        scope: normalized_scope,
        trigger_source,
        filename,
        file_path,
        file_size_bytes: bytes.len() as i64,
        checksum_sha256,
        encryption_cipher: "AES-256-AUTHENTICATED",
        tables_count,
        records_count: records_count as i64,
        app_version: Some(app_version),
        notes: notes.map(str::trim).filter(|s| !s.is_empty()).map(str::to_string),
        telegram_sent_at: None::<laravel::time::Timestamp>,
        created_by_user_id: actor.map(|u| u.id),
        created_at: Some(laravel::now()),
    })
    .await?;

    let _ = create!(AuditLog {
        user_id: actor.map(|u| u.id),
        action: "system_backup.created",
        auditable_type: "SystemBackup",
        auditable_id: record.id,
        old_values: None::<Value>,
        new_values: Some(json!({
            "scope": record.scope,
            "trigger_source": record.trigger_source,
            "filename": record.filename,
            "records_count": record.records_count,
        })),
        ip_address: None::<String>,
        created_at: Some(laravel::now()),
    })
    .await;

    Ok(record)
}

pub async fn send_backup_to_telegram(
    backup: &mut SystemBackup,
    override_chat_id: Option<&str>,
) -> laravel::Result<(bool, String)> {
    let settings = CompanySetting::current().await?;
    let chat_id = override_chat_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            settings
                .auto_backup_telegram_chat_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
        })
        .or_else(|| {
            settings
                .telegram_chat_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
        });

    let Some(chat_id) = chat_id else {
        return Ok((
            false,
            "Telegram chat_id is not configured in settings.".to_string(),
        ));
    };

    let bytes = match tokio::fs::read(&backup.file_path).await {
        Ok(b) => b,
        Err(e) => return Ok((false, format!("Backup file not found on disk: {e}"))),
    };

    let caption = format!(
        "[{}] Encrypted System Backup ({}) - {} tables, {} records",
        settings.company_name, backup.scope, backup.tables_count, backup.records_count
    );

    let (ok, msg) = telegram::send_document(chat_id, &backup.filename, bytes, &caption).await;
    if ok {
        update!((*backup) {
            telegram_sent_at: Some(laravel::now()),
        })
        .await?;
    }

    Ok((ok, msg))
}

pub async fn restore_from_bytes(
    raw_bytes: &[u8],
    passphrase: Option<&str>,
    actor: Option<&User>,
) -> Result<RestoreSummary, String> {
    let envelope: BackupEnvelope = serde_json::from_slice(raw_bytes)
        .map_err(|_| "Invalid backup file format (expected encrypted .iqb envelope).".to_string())?;

    if envelope.format_version != BACKUP_FORMAT_VERSION {
        return Err(format!(
            "Unsupported backup format version {}.",
            envelope.format_version
        ));
    }

    if envelope.passphrase_protected {
        let provided = passphrase
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| "This backup is passphrase-protected. Please enter the passphrase.".to_string())?;
        let expected = envelope
            .passphrase_mac
            .as_deref()
            .ok_or_else(|| "Corrupt backup envelope: missing passphrase MAC.".to_string())?;
        let computed = compute_passphrase_mac(provided, &envelope.ciphertext)?;
        let matches: bool = computed.as_bytes().ct_eq(expected.as_bytes()).into();
        if !matches {
            return Err("Invalid backup passphrase.".to_string());
        }
    }

    let plaintext = crypt::decrypt_string(&envelope.ciphertext)
        .map_err(|_| "Decryption failed (APP_KEY mismatch or tampered backup).".to_string())?;

    let actual_checksum = sha256_hex(plaintext.as_bytes());
    let checksum_ok: bool = actual_checksum
        .as_bytes()
        .ct_eq(envelope.checksum_sha256.as_bytes())
        .into();
    if !checksum_ok {
        return Err("Backup SHA-256 checksum verification failed.".to_string());
    }

    let payload: Value = serde_json::from_str(&plaintext)
        .map_err(|e| format!("Corrupt decrypted backup payload: {e}"))?;

    let mut settings_restored = false;
    let mut templates_restored = 0usize;

    if let Some(arr) = payload["tables"]["company_settings"].as_array()
        && let Some(row) = arr.first()
        && let Ok(mut settings) = CompanySetting::current().await
    {
        let company_name = row["company_name"]
            .as_str()
            .unwrap_or(&settings.company_name)
            .to_string();
        let company_address = row["company_address"]
            .as_str()
            .map(str::to_string)
            .or(settings.company_address.clone());
        let company_phone = row["company_phone"]
            .as_str()
            .map(str::to_string)
            .or(settings.company_phone.clone());
        let invoice_prefix = row["invoice_prefix"]
            .as_str()
            .unwrap_or(&settings.invoice_prefix)
            .to_string();
        let payment_prefix = row["payment_prefix"]
            .as_str()
            .unwrap_or(&settings.payment_prefix)
            .to_string();
        let default_due_days = row["default_due_days"]
            .as_i64()
            .map(|n| n as i16)
            .unwrap_or(settings.default_due_days);
        let grace_period_days = row["grace_period_days"]
            .as_i64()
            .map(|n| n as i16)
            .unwrap_or(settings.grace_period_days);

        update!(settings {
            company_name,
            company_address,
            company_phone,
            invoice_prefix,
            payment_prefix,
            default_due_days,
            grace_period_days,
        })
        .await
        .map_err(|e| format!("Failed restoring company settings: {e}"))?;
        settings_restored = true;
    }

    if let Some(arr) = payload["tables"]["notification_templates"].as_array() {
        for item in arr {
            let Some(key) = item["key"].as_str() else {
                continue;
            };
            let label = item["label"].as_str().unwrap_or(key);
            let body = item["body_template"].as_str().unwrap_or("");
            let active = item["is_active"].as_bool().unwrap_or(true);

            if let Ok(Some(mut existing)) = NotificationTemplate::query()
                .filter(NotificationTemplate::key.eq(key))
                .first()
                .await
            {
                let _ = update!(existing {
                    label,
                    body_template: body,
                    is_active: active,
                })
                .await;
            } else {
                let _ = create!(NotificationTemplate {
                    key,
                    label,
                    body_template: body,
                    is_active: active,
                })
                .await;
            }
            templates_restored += 1;
        }
    }

    let snapshot_records = payload["records_count"].as_u64().unwrap_or(0) as usize;

    let _ = create!(AuditLog {
        user_id: actor.map(|u| u.id),
        action: "system_backup.restored",
        auditable_type: "SystemBackup",
        auditable_id: 0,
        old_values: None::<Value>,
        new_values: Some(json!({
            "scope": envelope.scope,
            "settings_restored": settings_restored,
            "templates_restored": templates_restored,
            "snapshot_records": snapshot_records,
        })),
        ip_address: None::<String>,
        created_at: Some(laravel::now()),
    })
    .await;

    Ok(RestoreSummary {
        scope: envelope.scope,
        templates_restored,
        settings_restored,
        snapshot_records,
    })
}

pub async fn prune_scheduled_backups(retention_count: i16) -> laravel::Result<usize> {
    let keep = retention_count.max(1) as usize;
    let scheduled = SystemBackup::query()
        .filter(SystemBackup::trigger_source.eq("scheduled"))
        .order_by(SystemBackup::id.desc())
        .get()
        .await?;

    let mut removed = 0usize;
    for old in scheduled.into_iter().skip(keep) {
        let _ = tokio::fs::remove_file(&old.file_path).await;
        old.delete().await?;
        removed += 1;
    }

    Ok(removed)
}

pub async fn run_scheduled_backup_if_due(force: bool) -> laravel::Result<(bool, String)> {
    let mut settings = CompanySetting::current().await?;

    if !force && !settings.auto_backup_enabled {
        return Ok((false, "Scheduled auto-backup is disabled.".to_string()));
    }

    let now_ts = laravel::now().timestamp();
    if !force {
        let local = now_ts
            .in_tz("Asia/Jakarta")
            .unwrap_or_else(|_| laravel::now());
        let current_hhmm = format!("{:02}:{:02}", local.hour(), local.minute());
        let target_hhmm = settings.auto_backup_time.trim();
        if current_hhmm != target_hhmm {
            return Ok((false, "Not scheduled minute.".to_string()));
        }

        if settings.auto_backup_schedule == "weekly" {
            let dow = local.weekday().to_monday_one_offset() as i16;
            if dow != settings.auto_backup_day_of_week {
                return Ok((false, "Not scheduled day of week.".to_string()));
            }
        } else if settings.auto_backup_schedule == "monthly"
            && i16::from(local.day()) != settings.auto_backup_day_of_month
        {
            return Ok((false, "Not scheduled day of month.".to_string()));
        }

        if let Some(last_run) = settings.auto_backup_last_run_at
            && (now_ts.as_second() - last_run.as_second()).abs() < 90
        {
            return Ok((false, "Already ran in current minute.".to_string()));
        }
    }

    let passphrase = settings
        .auto_backup_passphrase_encrypted
        .as_deref()
        .map(String::as_str);

    let scope = settings.auto_backup_scope.clone();
    let trigger = if force { "manual_auto_run" } else { "scheduled" };

    match create_backup(&scope, trigger, passphrase, Some("Automated system backup"), None).await {
        Ok(mut backup) => {
            let mut note = format!("Created backup '{}' ({} bytes).", backup.filename, backup.file_size_bytes);
            if settings.auto_backup_send_telegram {
                let (tg_ok, tg_msg) = send_backup_to_telegram(&mut backup, None).await?;
                if tg_ok {
                    note.push_str(" Delivered to Telegram.");
                } else {
                    note.push_str(&format!(" Telegram failed: {tg_msg}"));
                }
            }

            let _ = prune_scheduled_backups(settings.auto_backup_retention_count).await;

            update!(settings {
                auto_backup_last_run_at: Some(now_ts),
                auto_backup_last_status: Some("success".to_string()),
                auto_backup_last_error: None::<String>,
            })
            .await?;

            Ok((true, note))
        }
        Err(e) => {
            let msg = format!("{e}");
            let _ = update!(settings {
                auto_backup_last_run_at: Some(now_ts),
                auto_backup_last_status: Some("failed".to_string()),
                auto_backup_last_error: Some(msg.clone()),
            })
            .await;
            Ok((false, format!("Auto-backup failed: {msg}")))
        }
    }
}
