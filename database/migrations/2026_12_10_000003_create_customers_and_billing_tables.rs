use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("customers", |table| {
            table.id();
            table
                .foreign_id("user_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table.string("customer_code").length(30).unique();
            table.string("full_name").length(150);
            table.string("nik_npwp").length(30).nullable();
            table.string("phone_whatsapp").length(25).index();
            table.string("email").length(150).nullable();
            table.text("installation_address");
            table.decimal("latitude", 10, 7).nullable();
            table.decimal("longitude", 10, 7).nullable();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("subscriptions", |table| {
            table.id();
            table
                .foreign_id("customer_id")
                .references("customers")
                .cascade_on_delete();
            table.foreign_id("package_id").references("packages");
            table
                .foreign_id("mikrotik_router_id")
                .references("mikrotik_routers");
            table.string("service_username").length(80).unique();
            table.text("service_password_encrypted");
            table.string("static_ip_address").length(45).nullable();
            table.string("isolir_profile_name").length(80).nullable();
            table.small_integer("billing_day").default(1);
            table.small_integer("isolir_day").nullable();
            table.boolean("auto_isolate").default(true);
            table.date("next_billing_date").index();
            table
                .string("status")
                .length(30)
                .default("pending_installation")
                .index();
            table.timestamp("activated_at").nullable();
            table.timestamp("isolated_at").nullable();
            table
                .string("mikrotik_sync_status")
                .length(30)
                .default("synced")
                .index();
            table.string("mikrotik_pending_action").length(30).nullable();
            table.boolean("mikrotik_pending_notify").default(false);
            table.big_integer("mikrotik_pending_invoice_id").nullable().index();
            table.integer("mikrotik_sync_attempts").default(0);
            table.text("mikrotik_last_sync_error").nullable();
            table.timestamp("mikrotik_last_synced_at").nullable();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("invoices", |table| {
            table.id();
            table.string("invoice_number").length(40).unique();
            table.string("public_token").length(64).unique();
            table
                .foreign_id("subscription_id")
                .references("subscriptions");
            table.foreign_id("customer_id").references("customers");
            table.date("billing_period_start");
            table.date("billing_period_end");
            table.decimal("subtotal", 12, 2);
            table.decimal("tax_amount", 12, 2).default("0.00");
            table.decimal("gateway_fee_charged", 12, 2).default("0.00");
            table.decimal("total_amount", 12, 2);
            table.integer("payment_attempt_count").default(0);
            table.string("status").length(20).default("unpaid").index();
            table.date("due_date").index();
            table.timestamp("paid_at").nullable();
            table.string("cancelled_reason").length(180).nullable();
            table.timestamps();

            table
                .unique(["subscription_id", "billing_period_start"])
                .name("uq_invoices_sub_period");
        })
        .await?;

    tx.schema()
        .create("payments", |table| {
            table.id();
            table
                .foreign_id("invoice_id")
                .references("invoices")
                .cascade_on_delete();
            table.integer("attempt_number").default(1);
            table.string("payment_code").length(60).unique();
            table.string("external_reference").length(100).nullable().unique();
            table.string("gateway").length(30).default("sumopod_qris");
            table.decimal("amount", 12, 2);
            table.decimal("gateway_fee", 12, 2).default("0.00");
            table.decimal("net_amount", 12, 2).default("0.00");
            table.text("qris_string").nullable();
            table.text("payment_url").nullable();
            table.timestamp("qris_expires_at").nullable().index();
            table.string("status").length(20).default("pending");
            table.timestamp("paid_at").nullable();
            table.timestamp("settled_at").nullable();
            table
                .foreign_id("recorded_by_user_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table.timestamps();

            table
                .index(["invoice_id", "status", "qris_expires_at"])
                .name("idx_payments_invoice_status_exp");
        })
        .await?;

    tx.schema()
        .create("payment_webhook_logs", |table| {
            table.id();
            table.string("svix_id").length(120).nullable().unique();
            table.string("external_reference").length(100).nullable().index();
            table.string("payment_code").length(60).nullable().index();
            table.string("event_type").length(60);
            table.string("verification_method").length(30);
            table.boolean("signature_valid").default(false);
            table.integer("http_status_returned");
            table.string("processing_status").length(40);
            table.text("error_message").nullable();
            table.json("headers_json").nullable();
            table.json("payload_json");
            table.timestamp("processed_at").nullable();
            table.timestamp("created_at").nullable();
        })
        .await
}
