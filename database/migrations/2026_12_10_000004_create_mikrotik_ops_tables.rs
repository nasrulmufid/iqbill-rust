use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("mikrotik_provisioning_logs", |table| {
            table.id();
            table
                .foreign_id("subscription_id")
                .references("subscriptions")
                .cascade_on_delete();
            table
                .foreign_id("mikrotik_router_id")
                .references("mikrotik_routers");
            table.string("action").length(40);
            table.string("trigger_source").length(40);
            table.boolean("is_success");
            table.text("response_message").nullable();
            table.timestamp("created_at").nullable();
        })
        .await?;

    tx.schema()
        .create("pppoe_usage_logs", |table| {
            table.id();
            table
                .foreign_id("subscription_id")
                .references("subscriptions")
                .cascade_on_delete();
            table
                .foreign_id("mikrotik_router_id")
                .references("mikrotik_routers")
                .cascade_on_delete();
            table.string("session_id").length(80).nullable();
            table.string("address").length(45).nullable();
            table.big_integer("rx_bytes_delta").default(0);
            table.big_integer("tx_bytes_delta").default(0);
            table.big_integer("last_counter_rx").default(0);
            table.big_integer("last_counter_tx").default(0);
            table.big_integer("uptime_seconds").default(0);
            table.date("recorded_date").index();
            table.timestamp("recorded_at");

            table
                .index(["subscription_id", "recorded_date"])
                .name("idx_usage_sub_date");
        })
        .await?;

    tx.schema()
        .create("mikrotik_backups", |table| {
            table.id();
            table
                .foreign_id("mikrotik_router_id")
                .references("mikrotik_routers")
                .cascade_on_delete();
            table.string("backup_type").length(30).default("export_rsc");
            table.string("filename").length(180);
            table.string("file_path").length(255);
            table.big_integer("file_size_bytes").default(0);
            table.text("notes").nullable();
            table
                .foreign_id("created_by_user_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table.timestamp("created_at").nullable();
        })
        .await
}
