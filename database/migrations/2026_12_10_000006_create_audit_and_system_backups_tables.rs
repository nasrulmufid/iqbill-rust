use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("audit_logs", |table| {
            table.id();
            table
                .foreign_id("user_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table.string("action").length(100);
            table.string("auditable_type").length(150);
            table.big_integer("auditable_id");
            table.json("old_values").nullable();
            table.json("new_values").nullable();
            table.string("ip_address").length(45).nullable();
            table.timestamp("created_at").nullable();

            table.index(["auditable_type", "auditable_id"]);
        })
        .await?;

    tx.schema()
        .create("system_backups", |table| {
            table.id();
            table.string("scope").length(30).index();
            table.string("trigger_source").length(20).default("manual").index();
            table.string("filename").length(190).unique();
            table.string("file_path").length(255);
            table.big_integer("file_size_bytes").default(0);
            table.string("checksum_sha256").length(64);
            table.string("encryption_cipher").length(40).default("aes-256-gcm");
            table.integer("tables_count").default(0);
            table.big_integer("records_count").default(0);
            table.string("app_version").length(40).nullable();
            table.string("notes").length(500).nullable();
            table.timestamp("telegram_sent_at").nullable();
            table
                .foreign_id("created_by_user_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table.timestamp("created_at").nullable().index();
        })
        .await
}
