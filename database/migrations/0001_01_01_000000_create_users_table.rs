use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("users", |table| {
            table.id();
            table.string("name").length(120);
            table.string("email").length(150).nullable().unique();
            table.string("username").length(80).nullable().unique();
            table.string("phone").length(25).nullable().unique();
            table.timestamp("email_verified_at").nullable();
            table.string("password");
            table.string("role").length(30).default("customer").index();
            table.boolean("is_active").default(true);
            table.boolean("must_change_password").default(false);
            table.timestamp("password_changed_at").nullable();
            table.timestamp("last_login_at").nullable();
            table.remember_token();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("password_reset_tokens", |table| {
            table.string("email").primary();
            table.string("token");
            table.timestamp("created_at").nullable();
        })
        .await?;

    tx.schema()
        .create("sessions", |table| {
            table.string("id").primary();
            table.big_integer("user_id").nullable().index();
            table.string("ip_address").length(45).nullable();
            table.text("user_agent").nullable();
            table.long_text("payload");
            table.timestamp("last_activity").index();
        })
        .await
}
