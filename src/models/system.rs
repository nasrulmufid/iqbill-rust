use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;

use crate::models::User;

#[model]
pub struct AuditLog {
    pub id: i64,
    pub user_id: Option<i64>,
    pub action: String,
    pub auditable_type: String,
    pub auditable_id: i64,
    pub old_values: Option<serde_json::Value>,
    pub new_values: Option<serde_json::Value>,
    pub ip_address: Option<String>,
    pub created_at: Option<Timestamp>,

    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
}

#[model]
pub struct SystemBackup {
    pub id: i64,
    pub scope: String,
    #[default]
    pub trigger_source: String,
    pub filename: String,
    pub file_path: String,
    #[default]
    pub file_size_bytes: i64,
    pub checksum_sha256: String,
    #[default]
    pub encryption_cipher: String,
    #[default]
    pub tables_count: i32,
    #[default]
    pub records_count: i64,
    pub app_version: Option<String>,
    pub notes: Option<String>,
    pub telegram_sent_at: Option<Timestamp>,
    pub created_by_user_id: Option<i64>,
    pub created_at: Option<Timestamp>,

    #[belongs_to(foreign_key = "created_by_user_id")]
    pub created_by: BelongsTo<Option<User>>,
}
