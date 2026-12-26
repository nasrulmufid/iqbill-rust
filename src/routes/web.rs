use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::prelude::*;

use crate::http::handlers::{admin, api, auth, home, portal, public_payments};
use crate::http::middleware::{ensure_password_changed, ensure_roles, ensure_user_is_active};
use crate::models::UserRole;

const STAFF_ROLES: &[UserRole] = &[UserRole::SuperAdmin, UserRole::Finance, UserRole::Noc];
const FINANCE_ROLES: &[UserRole] = &[UserRole::SuperAdmin, UserRole::Finance];
const NOC_ROLES: &[UserRole] = &[UserRole::SuperAdmin, UserRole::Noc];
const SUPER_ADMIN_ONLY: &[UserRole] = &[UserRole::SuperAdmin];

pub fn routes(route: &mut Router) {
    route.get("/", home::show);
    route.get("/bayar/{public_token}", public_payments::show);

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", auth::sessions::create);
        route.post("/login", auth::sessions::store);
    });

    route
        .post("/logout", auth::sessions::destroy)
        .middleware(Authenticate);

    route
        .prefix("/admin")
        .middleware(Authenticate)
        .middleware(ensure_user_is_active)
        .middleware(ensure_roles(SUPER_ADMIN_ONLY))
        .group(|route| {
            route.get("/setup-password", auth::initial_passwords::edit);
            route.put("/setup-password", auth::initial_passwords::update);
        });

    route
        .prefix("/portal")
        .middleware(Authenticate)
        .middleware(ensure_user_is_active)
        .middleware(ensure_password_changed)
        .group(|route| {
            route.get("/dashboard", portal::dashboard::show);

            // Portal Invoices
            route.get("/invoices", portal::invoices::index);
            route.get(
                "/invoices/{invoice}/download",
                portal::invoice_downloads::show,
            );
            route.get("/invoices/{invoice}/print", portal::invoice_prints::show);
            route.get("/invoices/{invoice}/status", portal::invoice_statuses::show);
            route.post(
                "/invoices/{invoice}/session",
                portal::invoice_sessions::store,
            );
            route.get("/invoices/{invoice}", portal::invoices::show);

            // Portal Support Tickets
            route.get("/tickets", portal::tickets::index);
            route.post("/tickets", portal::tickets::store);
            route.get("/tickets/{ticket}", portal::tickets::show);
            route.post("/tickets/{ticket}/reply", portal::ticket_replies::store);

            // Portal Account
            route.get("/account", portal::accounts::edit);
            route.put("/account/profile", portal::accounts::update_profile);
            route.put("/account/password", portal::accounts::update_password);
        });

    route
        .prefix("/admin")
        .middleware(Authenticate)
        .middleware(ensure_user_is_active)
        .middleware(ensure_password_changed)
        .middleware(ensure_roles(STAFF_ROLES))
        .group(|route| {
            route.get("/dashboard", admin::dashboard::show);
            route.post("/scheduler/run", admin::scheduler_runs::store);
            route.get("/invoices", admin::invoices::index);
            route.get("/invoices/{invoice}", admin::invoices::show);
            route.post(
                "/invoices/{invoice}/sync-payment",
                admin::invoice_payment_syncs::store,
            );
            route.post(
                "/invoices/{invoice}/reset-payment",
                admin::invoice_payment_resets::store,
            );
            route.get("/webhooks", admin::webhooks::index);
            route.get("/monitoring", admin::monitoring::index);
            route.post("/monitoring/ping-worker", admin::monitoring::ping_worker);
            route.post(
                "/monitoring/flush-failed-jobs",
                admin::monitoring::flush_failed_jobs,
            );
            route.get("/whatsapp/broadcast", admin::whatsapp_broadcast::index);
            route.post("/whatsapp/broadcast", admin::whatsapp_broadcast::store);
            route.get(
                "/whatsapp/broadcast/{whatsapp_broadcast}/logs",
                admin::whatsapp_broadcast::logs,
            );
            route.get(
                "/customers/quick-search",
                admin::customer_quick_search::index,
            );

            // Admin Support Tickets
            route.get("/tickets", admin::tickets::index);
            route.get("/tickets/{ticket}", admin::tickets::show);
            route.post("/tickets/{ticket}/claim", admin::ticket_claims::store);
            route.post("/tickets/{ticket}/reply", admin::ticket_replies::store);
            route.patch("/tickets/{ticket}/status", admin::ticket_statuses::update);

            route.middleware(ensure_roles(FINANCE_ROLES)).group(|route| {
                route.post(
                    "/invoices/{invoice}/manual-payment",
                    admin::invoice_manual_payments::store,
                );
                route.post(
                    "/subscriptions/{subscription}/receive-cash",
                    admin::subscription_cash_payments::store,
                );
                route.get("/finance", admin::finance::index);
                route.get("/finance/export", admin::finance::export);
            });

            route.middleware(ensure_roles(NOC_ROLES)).group(|route| {
                // Packages
                route.get("/packages", admin::packages::index);
                route.post("/packages", admin::packages::store);
                route.put("/packages/{package}", admin::packages::update);
                route.delete("/packages/{package}", admin::packages::destroy);

                // MikroTik Routers & Actions
                route.get("/routers", admin::routers::index);
                route.post("/routers", admin::routers::store);
                route.put("/routers/{mikrotik_router}", admin::routers::update);
                route.delete("/routers/{mikrotik_router}", admin::routers::destroy);
                route.post(
                    "/mikrotik/{mikrotik_router}/test-connection",
                    admin::mikrotik_actions::test_connection,
                );
                route.post(
                    "/mikrotik/{mikrotik_router}/sync-from-db",
                    admin::mikrotik_actions::sync_from_db,
                );
                route.post(
                    "/mikrotik/{mikrotik_router}/sync-ips",
                    admin::mikrotik_actions::sync_ips_from_mikrotik,
                );
                route.post(
                    "/mikrotik/{mikrotik_router}/setup-firewall",
                    admin::mikrotik_actions::setup_firewall,
                );
                route.post(
                    "/mikrotik/reconcile-pending",
                    admin::mikrotik_actions::reconcile_all,
                );
                route.post(
                    "/mikrotik/{mikrotik_router}/reconcile",
                    admin::mikrotik_actions::reconcile_router,
                );

                // Customers + Spreadsheets + Bulk Active Period + Portal Account
                route.get("/customers", admin::customers::index);
                route.post("/customers", admin::customers::store);
                route.get("/customers/export", admin::customer_spreadsheets::export);
                route.get(
                    "/customers/import-template",
                    admin::customer_spreadsheets::template,
                );
                route.post("/customers/import", admin::customer_spreadsheets::import);
                route.post(
                    "/customers/bulk-active-period",
                    admin::customer_bulk_active_periods::store,
                );
                route.get("/customers/{customer}", admin::customers::show);
                route.put("/customers/{customer}", admin::customers::update);
                route.post(
                    "/customers/{customer}/portal-account",
                    admin::customer_portal_accounts::store,
                );
                route.delete("/customers/{customer}", admin::customers::destroy);

                // Subscriptions + Manual Active Period + Provision/Reconcile
                route.get("/subscriptions", admin::subscriptions::index);
                route.get(
                    "/subscriptions/check-ip",
                    admin::subscription_ip_checks::show,
                );
                route.post("/subscriptions", admin::subscriptions::store);
                route.put(
                    "/subscriptions/{subscription}",
                    admin::subscriptions::update,
                );
                route.patch(
                    "/subscriptions/{subscription}/active-period",
                    admin::subscription_active_periods::update,
                );
                route.patch(
                    "/subscriptions/{subscription}/pppoe-credentials",
                    admin::subscription_pppoe_credentials::update,
                );
                route.post(
                    "/subscriptions/{subscription}/provision",
                    admin::mikrotik_actions::provision_subscription,
                );
                route.post(
                    "/subscriptions/{subscription}/sync-ip",
                    admin::mikrotik_actions::sync_subscription_ip,
                );
                route.post(
                    "/subscriptions/{subscription}/reconcile",
                    admin::mikrotik_actions::reconcile_subscription,
                );
                route.delete(
                    "/subscriptions/{subscription}",
                    admin::subscriptions::destroy,
                );

                // MikroTik PPPoE, Usage, Backups
                route.get("/mikrotik/pppoe", admin::mikrotik_pppoe::index);
                route.get("/mikrotik/pppoe/traffic", admin::mikrotik_pppoe::traffic);
                route.post("/mikrotik/pppoe/disconnect", admin::mikrotik_pppoe::disconnect);
                route.post("/mikrotik/pppoe/secrets", admin::mikrotik_pppoe::store_secret);
                route.post(
                    "/mikrotik/pppoe/secrets/toggle",
                    admin::mikrotik_pppoe::toggle_secret,
                );
                route.post(
                    "/mikrotik/pppoe/secrets/delete",
                    admin::mikrotik_pppoe::destroy_secret,
                );
                route.post(
                    "/mikrotik/pppoe/profiles",
                    admin::mikrotik_pppoe::store_profile,
                );
                route.post(
                    "/mikrotik/pppoe/profiles/delete",
                    admin::mikrotik_pppoe::destroy_profile,
                );
                route.get("/mikrotik/usage", admin::mikrotik_usage::index);
                route.post("/mikrotik/usage/sync", admin::mikrotik_usage::sync);
                route.get("/mikrotik/backups", admin::mikrotik_backups::index);
                route.post("/mikrotik/backups", admin::mikrotik_backups::store);
                route.get(
                    "/mikrotik/backups/{mikrotik_backup}/download",
                    admin::mikrotik_backups::download,
                );
                route.delete(
                    "/mikrotik/backups/{mikrotik_backup}",
                    admin::mikrotik_backups::destroy,
                );
            });

            route
                .middleware(ensure_roles(SUPER_ADMIN_ONLY))
                .group(|route| {
                    route.get("/settings/payment", admin::payment_settings::edit);
                    route.put("/settings/payment", admin::payment_settings::update);
                    route.post(
                        "/settings/sumopod/test-connection",
                        admin::payment_settings::test_sumopod,
                    );
                    route.post(
                        "/settings/telegram/test",
                        admin::payment_settings::test_telegram,
                    );

                    // GoWA Device & Templates
                    route.get("/whatsapp/device", admin::whatsapp_device::index);
                    route.post("/whatsapp/device/qr", admin::whatsapp_device::qr);
                    route.post(
                        "/whatsapp/device/pair-code",
                        admin::whatsapp_device::pair_code,
                    );
                    route.post(
                        "/whatsapp/device/reconnect",
                        admin::whatsapp_device::reconnect,
                    );
                    route.post("/whatsapp/device/logout", admin::whatsapp_device::logout);
                    route.put(
                        "/whatsapp/device/settings",
                        admin::whatsapp_device::update_settings,
                    );
                    route.post(
                        "/whatsapp/device/test-send",
                        admin::whatsapp_device::test_send,
                    );
                    route.get("/whatsapp/templates", admin::whatsapp_templates::index);
                    route.put(
                        "/whatsapp/templates/{notification_template}",
                        admin::whatsapp_templates::update,
                    );

                    // Application User Management
                    route.get("/users", admin::users::index);
                    route.post("/users", admin::users::store);
                    route.put("/users/{user}", admin::users::update);
                    route.patch("/users/{user}/toggle", admin::users::toggle);
                    route.delete("/users/{user}", admin::users::destroy);

                    // System Database & Config Backup / Restore
                    route.get("/system-backups", admin::system_backups::index);
                    route.post("/system-backups", admin::system_backups::store);
                    route.put(
                        "/system-backups/schedule",
                        admin::system_backups::update_schedule,
                    );
                    route.post(
                        "/system-backups/run-now",
                        admin::system_backups::run_now,
                    );
                    route.post(
                        "/system-backups/restore-upload",
                        admin::system_backups::restore_upload,
                    );
                    route.get(
                        "/system-backups/{system_backup}/download",
                        admin::system_backups::download,
                    );
                    route.post(
                        "/system-backups/{system_backup}/send-telegram",
                        admin::system_backups::send_telegram,
                    );
                    route.post(
                        "/system-backups/{system_backup}/restore",
                        admin::system_backups::restore_stored,
                    );
                    route.delete(
                        "/system-backups/{system_backup}",
                        admin::system_backups::destroy,
                    );

                    // Database Management (Private phpMyAdmin Proxy with SuperAdmin Token)
                    route.get("/database", admin::database_console::index);
                    route.post("/database/session", admin::database_console::store);
                    route.delete("/database/session", admin::database_console::destroy);
                    route.any("/phpmyadmin", admin::phpmyadmin_proxy::handle_root);
                    route.any("/phpmyadmin/{*path}", admin::phpmyadmin_proxy::handle_path);

                    // Void Manual Cash Payment (SuperAdmin Only)
                    route.post(
                        "/invoices/{invoice}/void-cash-payment",
                        admin::invoice_cash_voids::store,
                    );
                });
        });

    route
        .prefix("/api")
        .middleware(Authenticate)
        .middleware(ensure_user_is_active)
        .middleware(ensure_password_changed)
        .middleware(ensure_roles(STAFF_ROLES))
        .group(|route| {
            route.get("/admin/metrics", api::health::metrics);
        });
}
