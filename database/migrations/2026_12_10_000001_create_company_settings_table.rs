use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("company_settings", |table| {
            table.id();
            table.string("company_name").length(150);
            table.text("company_address").nullable();
            table.string("company_phone").length(30).nullable();
            table.string("invoice_prefix").length(15).default("INV");
            table.string("payment_prefix").length(15).default("PAY");
            table.small_integer("default_due_days").default(7);
            table.small_integer("grace_period_days").default(3);
            table.boolean("pregenerate_qris_on_invoice").default(true);
            table.boolean("usage_tracking_enabled").default(true);

            table.string("sumopod_environment").length(20).default("sandbox");
            table.string("sumopod_sandbox_base_url").length(255).nullable();
            table.string("sumopod_live_base_url").length(255).nullable();
            table.text("sumopod_api_key_encrypted").nullable();
            table
                .string("sumopod_webhook_verification_mode")
                .length(20)
                .default("auto");
            table.text("sumopod_signing_secret_encrypted").nullable();
            table.text("sumopod_webhook_token_encrypted").nullable();
            table.string("sumopod_fee_bearer").length(20).default("merchant");

            table.string("wa_gateway_url").length(255).nullable();
            table.text("wa_api_token_encrypted").nullable();
            table.string("wa_basic_auth_user").length(100).nullable();
            table.text("wa_basic_auth_password_encrypted").nullable();
            table.string("wa_device_id").length(100).nullable();

            table.boolean("telegram_enabled").default(false);
            table.text("telegram_bot_token_encrypted").nullable();
            table.string("telegram_chat_id").length(60).nullable();
            table.boolean("telegram_notify_payment").default(true);
            table.boolean("telegram_notify_error").default(true);

            table.text("google_maps_api_key_encrypted").nullable();

            table.boolean("auto_backup_enabled").default(false);
            table.string("auto_backup_scope").length(20).default("full");
            table.string("auto_backup_schedule").length(20).default("daily");
            table.string("auto_backup_time").length(5).default("02:00");
            table.small_integer("auto_backup_day_of_week").default(0);
            table.small_integer("auto_backup_day_of_month").default(1);
            table.small_integer("auto_backup_retention_count").default(7);
            table.text("auto_backup_passphrase_encrypted").nullable();
            table.boolean("auto_backup_send_telegram").default(true);
            table.string("auto_backup_telegram_chat_id").length(60).nullable();
            table.timestamp("auto_backup_last_run_at").nullable();
            table.string("auto_backup_last_status").length(40).nullable();
            table.string("auto_backup_last_error").length(500).nullable();

            table.timestamps();
        })
        .await
}
