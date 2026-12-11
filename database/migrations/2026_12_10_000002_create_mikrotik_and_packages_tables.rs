use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("mikrotik_routers", |table| {
            table.id();
            table.string("name").length(100);
            table.string("ros_version_type").length(10).default("v7");
            table.string("host").length(120);
            table.integer("api_port").default(8728);
            table.integer("rest_port").default(443);
            table.integer("ssh_port").default(22);
            table.boolean("use_ssl").default(false);
            table.string("username").length(80);
            table.text("password_encrypted");
            table.string("isolir_address_list").length(80).default("ISOLIR");
            table.string("isolir_profile_name").length(80).nullable();
            table.boolean("is_active").default(true);
            table.boolean("is_reachable").default(true);
            table.timestamp("last_health_check_at").nullable();
            table.text("last_health_error").nullable();
            table.string("ros_version").length(30).nullable();
            table.timestamp("default_firewall_installed_at").nullable();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("packages", |table| {
            table.id();
            table.string("code").length(30).unique();
            table.string("name").length(100);
            table.text("description").nullable();
            table.string("service_type").length(20).default("pppoe");
            table.string("mikrotik_profile_name").length(80);
            table.integer("speed_download_mbps");
            table.integer("speed_upload_mbps");
            table.boolean("burst_enabled").default(false);
            table.string("burst_limit_download").length(20).nullable();
            table.string("burst_limit_upload").length(20).nullable();
            table.string("burst_threshold_download").length(20).nullable();
            table.string("burst_threshold_upload").length(20).nullable();
            table.integer("burst_time_download").nullable();
            table.integer("burst_time_upload").nullable();
            table.small_integer("priority").nullable();
            table.string("min_limit_download").length(20).nullable();
            table.string("min_limit_upload").length(20).nullable();
            table.decimal("price", 12, 2);
            table.decimal("tax_rate", 5, 2).default("0.00");
            table.boolean("is_active").default(true);
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("mikrotik_router_package", |table| {
            table.id();
            table
                .foreign_id("mikrotik_router_id")
                .references("mikrotik_routers")
                .cascade_on_delete();
            table
                .foreign_id("package_id")
                .references("packages")
                .cascade_on_delete();
            table.timestamps();

            table.unique(["mikrotik_router_id", "package_id"]);
        })
        .await
}
