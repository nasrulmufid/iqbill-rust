use laravel::crypt::Encrypted;
use laravel::model::{create, model};
use laravel::time::Timestamp;

#[model]
pub struct CompanySetting {
    pub id: i64,
    pub company_name: String,
    pub company_address: Option<String>,
    pub company_phone: Option<String>,
    #[default]
    pub invoice_prefix: String,
    #[default]
    pub payment_prefix: String,
    #[default]
    pub default_due_days: i16,
    #[default]
    pub grace_period_days: i16,
    #[default]
    pub pregenerate_qris_on_invoice: bool,
    #[default]
    pub usage_tracking_enabled: bool,

    #[default]
    pub sumopod_environment: String,
    pub sumopod_sandbox_base_url: Option<String>,
    pub sumopod_live_base_url: Option<String>,
    #[serde(skip)]
    pub sumopod_api_key_encrypted: Option<Encrypted<String>>,
    #[default]
    pub sumopod_webhook_verification_mode: String,
    #[serde(skip)]
    pub sumopod_signing_secret_encrypted: Option<Encrypted<String>>,
    #[serde(skip)]
    pub sumopod_webhook_token_encrypted: Option<Encrypted<String>>,
    #[default]
    pub sumopod_fee_bearer: String,

    pub wa_gateway_url: Option<String>,
    #[serde(skip)]
    pub wa_api_token_encrypted: Option<Encrypted<String>>,
    pub wa_basic_auth_user: Option<String>,
    #[serde(skip)]
    pub wa_basic_auth_password_encrypted: Option<Encrypted<String>>,
    pub wa_device_id: Option<String>,

    #[default]
    pub telegram_enabled: bool,
    #[serde(skip)]
    pub telegram_bot_token_encrypted: Option<Encrypted<String>>,
    pub telegram_chat_id: Option<String>,
    #[default]
    pub telegram_notify_payment: bool,
    #[default]
    pub telegram_notify_error: bool,

    #[serde(skip)]
    pub google_maps_api_key_encrypted: Option<Encrypted<String>>,

    #[default]
    pub auto_backup_enabled: bool,
    #[default]
    pub auto_backup_scope: String,
    #[default]
    pub auto_backup_schedule: String,
    #[default]
    pub auto_backup_time: String,
    #[default]
    pub auto_backup_day_of_week: i16,
    #[default]
    pub auto_backup_day_of_month: i16,
    #[default]
    pub auto_backup_retention_count: i16,
    #[serde(skip)]
    pub auto_backup_passphrase_encrypted: Option<Encrypted<String>>,
    #[default]
    pub auto_backup_send_telegram: bool,
    pub auto_backup_telegram_chat_id: Option<String>,
    pub auto_backup_last_run_at: Option<Timestamp>,
    pub auto_backup_last_status: Option<String>,
    pub auto_backup_last_error: Option<String>,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl CompanySetting {
    pub const DEFAULT_SUMOPOD_SANDBOX_BASE_URL: &'static str =
        "https://api-pay-sandbox.sumopod.com/api/v1/payments";
    pub const DEFAULT_SUMOPOD_LIVE_BASE_URL: &'static str =
        "https://api-pay.sumopod.com/api/v1/payments";

    pub async fn current() -> laravel::Result<Self> {
        if let Some(existing) = Self::query().order_by(Self::id.asc()).first().await? {
            return Ok(existing);
        }

        let app_name = laravel::config().app.name.clone();
        let company_name = if app_name.trim().is_empty() {
            "IQ Bill".to_string()
        } else {
            app_name
        };

        create!(CompanySetting {
            company_name,
            company_address: None::<String>,
            company_phone: None::<String>,
            sumopod_sandbox_base_url: Some(Self::DEFAULT_SUMOPOD_SANDBOX_BASE_URL.to_string()),
            sumopod_live_base_url: Some(Self::DEFAULT_SUMOPOD_LIVE_BASE_URL.to_string()),
            sumopod_api_key_encrypted: None::<String>,
            sumopod_signing_secret_encrypted: None::<String>,
            sumopod_webhook_token_encrypted: None::<String>,
            wa_gateway_url: None::<String>,
            wa_api_token_encrypted: None::<String>,
            wa_basic_auth_user: None::<String>,
            wa_basic_auth_password_encrypted: None::<String>,
            wa_device_id: None::<String>,
            telegram_bot_token_encrypted: None::<String>,
            telegram_chat_id: None::<String>,
            google_maps_api_key_encrypted: None::<String>,
            auto_backup_passphrase_encrypted: None::<String>,
            auto_backup_telegram_chat_id: None::<String>,
            auto_backup_last_run_at: None::<Timestamp>,
            auto_backup_last_status: None::<String>,
            auto_backup_last_error: None::<String>,
        })
        .await
    }

    pub fn resolved_auto_backup_telegram_chat_id(&self) -> Option<&str> {
        self.auto_backup_telegram_chat_id
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .or_else(|| {
                self.telegram_chat_id
                    .as_deref()
                    .map(str::trim)
                    .filter(|v| !v.is_empty())
            })
    }

    pub fn has_auto_backup_telegram_ready(&self) -> bool {
        self.telegram_bot_token_encrypted
            .as_deref()
            .is_some_and(|v| !v.trim().is_empty())
            && self.resolved_auto_backup_telegram_chat_id().is_some()
    }
}
