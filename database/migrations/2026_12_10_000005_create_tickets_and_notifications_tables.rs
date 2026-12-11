use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("tickets", |table| {
            table.id();
            table.string("ticket_number").length(30).unique();
            table
                .foreign_id("customer_id")
                .references("customers")
                .cascade_on_delete();
            table
                .foreign_id("subscription_id")
                .nullable()
                .references("subscriptions")
                .null_on_delete();
            table.string("category").length(30).default("gangguan");
            table.string("priority").length(20).default("medium");
            table.string("subject").length(180);
            table.text("description");
            table.string("status").length(20).default("open");
            table
                .foreign_id("assigned_to_user_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table.text("resolution_notes").nullable();
            table.timestamp("resolved_at").nullable();
            table.timestamp("closed_at").nullable();
            table.timestamps();

            table.index(["status", "priority"]);
        })
        .await?;

    tx.schema()
        .create("ticket_replies", |table| {
            table.id();
            table
                .foreign_id("ticket_id")
                .references("tickets")
                .cascade_on_delete();
            table
                .foreign_id("user_id")
                .references("users")
                .cascade_on_delete();
            table.text("message");
            table.boolean("is_internal_note").default(false);
            table.timestamp("created_at").nullable();
        })
        .await?;

    tx.schema()
        .create("notification_templates", |table| {
            table.id();
            table.string("key").length(60).unique();
            table.string("label").length(120);
            table.text("body_template");
            table.boolean("is_active").default(true);
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("whatsapp_broadcasts", |table| {
            table.id();
            table
                .foreign_id("created_by")
                .nullable()
                .references("users")
                .null_on_delete();
            table.string("title").length(150).nullable();
            table.string("target_segment").length(60).default("all");
            table.json("segment_filters").nullable();
            table.string("template_key").length(60).nullable();
            table.text("message_body");
            table.string("dispatch_mode").length(20).default("sync");
            table.integer("delay_seconds").default(2);
            table.integer("total_recipients").default(0);
            table.integer("sent_count").default(0);
            table.integer("failed_count").default(0);
            table.string("status").length(30).default("queued");
            table.timestamp("started_at").nullable();
            table.timestamp("completed_at").nullable();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("whatsapp_notification_logs", |table| {
            table.id();
            table
                .foreign_id("customer_id")
                .references("customers")
                .cascade_on_delete();
            table
                .foreign_id("invoice_id")
                .nullable()
                .references("invoices")
                .null_on_delete();
            table
                .foreign_id("broadcast_id")
                .nullable()
                .references("whatsapp_broadcasts")
                .null_on_delete();
            table.string("template_type").length(60);
            table.string("recipient_phone").length(25);
            table.text("message_body");
            table.string("delivery_status").length(20).default("queued");
            table.text("gateway_response").nullable();
            table.timestamp("created_at").nullable();
        })
        .await
}
