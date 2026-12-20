use app::actions::billing;
use app::console;
use app::jobs::{
    MikrotikProvisioningJob, QueueWorkerHeartbeatJob, SendTelegramNotificationJob,
    SendWhatsAppNotificationJob,
};
use app::models::{
    AuditLog, CompanySetting, Customer, Invoice, InvoiceStatus, MikrotikRouter, Package,
    Subscription, SubscriptionStatus, SystemBackup, User, UserRole,
};
use app::seeders;
use laravel::http::client;
use laravel::model::{create, update};
use laravel::queue;
use laravel::testing::prelude::*;

#[laravel::test]
async fn super_admin_can_manage_users_and_cannot_deactivate_self(
    app: Application,
) -> laravel::Result<()> {
    let admin = User::factory().super_admin().create().await?;
    let finance = User::factory().finance().create().await?;

    // Finance cannot access user management
    app.get("/admin/users")
        .acting_as(&finance)
        .await
        .assert_forbidden();

    app.get("/admin/users")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Users/Index");

    // Create a NOC staff account
    app.post("/admin/users")
        .acting_as(&admin)
        .json(json!({
            "name": "Rudi Teknisi",
            "email": "rudi@iqbill.test",
            "username": "rudinoc",
            "phone": "08123400001",
            "role": "noc",
            "password": "secretpassword123",
            "is_active": true,
            "must_change_password": false
        }))
        .await
        .assert_redirect();

    let created = User::query()
        .filter(User::email.eq("rudi@iqbill.test"))
        .first()
        .await?
        .expect("created user");
    assert_eq!(created.role, UserRole::Noc);
    assert!(created.is_active);

    // Toggle active status
    app.patch(format!("/admin/users/{}/toggle", created.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    assert!(!User::find_or_fail(created.id).await?.is_active);

    // Self-toggle and self-delete are blocked
    app.patch(format!("/admin/users/{}/toggle", admin.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    assert!(User::find_or_fail(admin.id).await?.is_active);

    app.delete(format!("/admin/users/{}", admin.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    assert!(User::find(admin.id).await?.is_some());

    // Delete created user
    app.delete(format!("/admin/users/{}", created.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    assert!(User::find(created.id).await?.is_none());

    assert!(AuditLog::query().count().await? >= 3);

    Ok(())
}

#[laravel::test]
async fn monitoring_metrics_and_worker_heartbeat_job(app: Application) -> laravel::Result<()> {
    let noc = User::factory().noc().create().await?;
    let customer = User::factory().customer().create().await?;

    // Customer cannot access monitoring or metrics API
    app.get("/admin/monitoring")
        .acting_as(&customer)
        .await
        .assert_forbidden();
    app.get("/api/admin/metrics")
        .acting_as(&customer)
        .await
        .assert_forbidden();

    app.get("/admin/monitoring")
        .acting_as(&noc)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Monitoring/Index");

    // Ping worker dispatches QueueWorkerHeartbeatJob
    {
        let q = queue::fake();
        app.post("/admin/monitoring/ping-worker")
            .acting_as(&noc)
            .await
            .assert_redirect();
        q.assert_pushed::<QueueWorkerHeartbeatJob>();
    }

    // Running job updates cached heartbeat visible via /api/admin/metrics
    app.job(QueueWorkerHeartbeatJob).await.assert_succeeded();

    app.get("/api/admin/metrics")
        .acting_as(&noc)
        .await
        .assert_ok()
        .assert_json_path("database_ok", true)
        .assert_json_path("queue_worker.status", "healthy");

    Ok(())
}

#[laravel::test]
async fn encrypted_system_backup_passphrase_restore_and_telegram_delivery(
    app: Application,
) -> laravel::Result<()> {
    app.seed(seeders::notification_templates).await;
    let admin = User::factory().super_admin().create().await?;

    let mut settings = CompanySetting::current().await?;
    update!(settings {
        company_name: "IQ Bill Original Net",
        telegram_enabled: true,
        telegram_bot_token_encrypted: Some("8888:BACKUPBOT"),
        telegram_chat_id: Some("-100555666".to_string()),
    })
    .await?;

    app.get("/admin/system-backups")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/SystemBackups/Index");

    // Create passphrase-protected full backup
    app.post("/admin/system-backups")
        .acting_as(&admin)
        .json(json!({
            "scope": "full",
            "passphrase": "my-vault-password",
            "notes": "Fase 5 verification snapshot"
        }))
        .await
        .assert_redirect();

    let backup = SystemBackup::query()
        .order_by(SystemBackup::id.desc())
        .first()
        .await?
        .expect("backup created");
    assert_eq!(backup.scope, "full");
    assert!(backup.file_size_bytes > 0);

    // Download verifies envelope is encrypted and does not leak plaintext company name
    let dl = app
        .get(format!("/admin/system-backups/{}/download", backup.id))
        .acting_as(&admin)
        .await;
    dl.assert_ok();
    let body = dl.text();
    assert!(body.contains("AES-256-AUTHENTICATED"));
    assert!(!body.contains("IQ Bill Original Net"));

    // Change company name, verify wrong passphrase fails restore
    update!(settings {
        company_name: "Temporary Changed Name",
    })
    .await?;

    app.post(format!("/admin/system-backups/{}/restore", backup.id))
        .acting_as(&admin)
        .json(json!({ "passphrase": "wrong-password" }))
        .await
        .assert_redirect();
    assert_eq!(
        CompanySetting::current().await?.company_name,
        "Temporary Changed Name"
    );

    // Correct passphrase restores original company name
    app.post(format!("/admin/system-backups/{}/restore", backup.id))
        .acting_as(&admin)
        .json(json!({ "passphrase": "my-vault-password" }))
        .await
        .assert_redirect();
    assert_eq!(
        CompanySetting::current().await?.company_name,
        "IQ Bill Original Net"
    );

    // Send archive to Telegram
    let http = client::fake().with(
        "api.telegram.org/*",
        json!({ "ok": true, "result": { "message_id": 77 } }),
    );
    app.post(format!("/admin/system-backups/{}/send-telegram", backup.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    http.assert_sent_count(1);
    assert!(
        SystemBackup::find_or_fail(backup.id)
            .await?
            .telegram_sent_at
            .is_some()
    );

    // Update schedule & run-now
    app.put("/admin/system-backups/schedule")
        .acting_as(&admin)
        .json(json!({
            "auto_backup_enabled": true,
            "auto_backup_scope": "config",
            "auto_backup_schedule": "daily",
            "auto_backup_time": "03:00",
            "auto_backup_day_of_week": 1,
            "auto_backup_day_of_month": 1,
            "auto_backup_retention_count": 7,
            "auto_backup_send_telegram": false
        }))
        .await
        .assert_redirect();

    app.post("/admin/system-backups/run-now")
        .acting_as(&admin)
        .await
        .assert_redirect();

    // Clean up all backup files created during test
    for b in SystemBackup::all().await? {
        app.delete(format!("/admin/system-backups/{}", b.id))
            .acting_as(&admin)
            .await
            .assert_redirect();
    }
    assert_eq!(SystemBackup::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn scheduled_billing_logic_and_queued_jobs(app: Application) -> laravel::Result<()> {
    let mut settings = CompanySetting::current().await?;
    update!(settings {
        default_due_days: 7,
        grace_period_days: 2,
        telegram_enabled: true,
        telegram_bot_token_encrypted: Some("7777:ALERTBOT"),
        telegram_chat_id: Some("-100111222".to_string()),
    })
    .await?;

    let today = billing::today_jakarta();
    let customer = Customer::factory().create().await?;
    let pkg = Package::factory().create().await?;
    let router = MikrotikRouter::factory().create().await?;

    // 1. Active sub with next_billing_date due soon -> generate_due_invoices creates 1 invoice
    let sub_due = create!(Subscription::factory() {
        customer: &customer,
        package: &pkg,
        router: &router,
        status: SubscriptionStatus::Active,
        next_billing_date: billing::add_days(today, 2),
    })
    .await?;

    let generated = console::billing::generate_due_invoices().await?;
    assert_eq!(generated, 1);

    // 2. Overdue invoice past grace period -> isolate_overdue_subscriptions isolates + queues jobs
    let mut inv = Invoice::query()
        .filter(Invoice::subscription_id.eq(sub_due.id))
        .first()
        .await?
        .expect("generated invoice");
    update!(inv {
        due_date: billing::add_days(today, -5),
    })
    .await?;

    {
        let q = queue::fake();
        let isolated = console::billing::isolate_overdue_subscriptions().await?;
        assert_eq!(isolated, 1);

        let updated_sub = Subscription::find_or_fail(sub_due.id).await?;
        assert_eq!(updated_sub.status, SubscriptionStatus::Isolated);
        assert_eq!(updated_sub.mikrotik_pending_action.as_deref(), Some("isolate"));

        q.assert_pushed_where::<MikrotikProvisioningJob>(|job| {
            job.subscription_id == sub_due.id && job.action == "isolate"
        });
        q.assert_pushed_where::<SendWhatsAppNotificationJob>(|job| {
            job.customer_id == customer.id && job.template_key == "service_isolated"
        });
    }

    // 3. Reminder dispatcher for invoice due today
    update!(inv {
        due_date: today,
        status: InvoiceStatus::Unpaid,
    })
    .await?;
    {
        let q = queue::fake();
        let reminded = console::billing::send_due_reminders().await?;
        assert_eq!(reminded, 1);
        q.assert_pushed_where::<SendWhatsAppNotificationJob>(|job| {
            job.invoice_id == Some(inv.id) && job.template_key == "invoice_due_today"
        });
    }

    // 4. Direct execution of SendTelegramNotificationJob
    let http = client::fake().with("api.telegram.org/*", json!({ "ok": true }));
    app.job(SendTelegramNotificationJob {
        message: "Test scheduled alert".to_string(),
    })
    .await
    .assert_succeeded();
    http.assert_sent_count(1);

    Ok(())
}

#[laravel::test]
async fn super_admin_phpmyadmin_token_gate_and_reverse_proxy(
    app: Application,
) -> laravel::Result<()> {
    let admin = User::factory().super_admin().create().await?;
    let finance = User::factory().finance().create().await?;

    // 1. Non-SuperAdmin is forbidden from /admin/database and /admin/phpmyadmin/
    app.get("/admin/database")
        .acting_as(&finance)
        .await
        .assert_forbidden();
    app.post("/admin/database/session")
        .acting_as(&finance)
        .await
        .assert_forbidden();
    app.get("/admin/phpmyadmin/")
        .acting_as(&finance)
        .await
        .assert_forbidden();

    // 2. SuperAdmin without active token is redirected to /admin/database on GET and gets 403 on POST
    app.get("/admin/database")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Database/Index")
        .equals("pma.has_active_session", false);

    app.get("/admin/phpmyadmin/")
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/database");

    app.post("/admin/phpmyadmin/index.php")
        .acting_as(&admin)
        .body("route=/sql")
        .await
        .assert_forbidden();

    // 3. SuperAdmin activates token -> session carries encrypted token -> proxy forwards to internal phpmyadmin
    let activated = app
        .post("/admin/database/session")
        .acting_as(&admin)
        .await;
    activated.assert_redirect();

    let http = client::fake().with(
        "phpmyadmin/*",
        |req: &laravel::http::client::Request| {
            if req.url().contains("redirect-test") {
                return client::response()
                    .status(302)
                    .header("location", "http://phpmyadmin/index.php?route=/database/structure");
            }
            if req.method() == laravel::http::Method::POST {
                return client::response()
                    .status(200)
                    .header("content-type", "application/json")
                    .json(json!({ "ok": true, "query": String::from_utf8_lossy(req.body()) }));
            }
            client::response()
                .status(200)
                .header("content-type", "text/html; charset=utf-8")
                .header("set-cookie", "phpMyAdmin=pma_sess_123; path=/; HttpOnly")
                .body("<html><title>phpMyAdmin</title></html>")
        },
    );

    let pma_get = app
        .get("/admin/phpmyadmin/")
        .acting_as(&admin)
        .with_cookies_from(&activated)
        .await;
    pma_get.assert_ok();
    assert!(pma_get.text().contains("phpMyAdmin"));

    // Upstream Set-Cookie path is scoped to /admin/phpmyadmin
    let set_cookie = pma_get.header("set-cookie").unwrap_or("");
    assert!(
        set_cookie.contains("Path=/admin/phpmyadmin"),
        "expected rewritten Set-Cookie path, got: {set_cookie}"
    );

    // IQ Bill's own session cookie must NEVER be forwarded to phpMyAdmin container
    http.assert_sent(|req| {
        req.url() == "http://phpmyadmin/"
            && req.has_header("x-forwarded-prefix", "/admin/phpmyadmin")
            && req
                .header("cookie")
                .is_none_or(|c| !c.contains("iqbill_session"))
    });

    // Redirects from upstream are rewritten under /admin/phpmyadmin/
    app.get("/admin/phpmyadmin/redirect-test")
        .acting_as(&admin)
        .with_cookies_from(&activated)
        .await
        .assert_redirect_to("/admin/phpmyadmin/index.php?route=/database/structure");

    // POST to phpMyAdmin bypasses Laravel CSRF (phpMyAdmin enforces its own CSRF) while keeping SuperAdmin token gate
    app.post("/admin/phpmyadmin/index.php?route=/sql")
        .acting_as(&admin)
        .with_cookies_from(&activated)
        .header("content-type", "application/x-www-form-urlencoded")
        .body("sql_query=SELECT+1")
        .await
        .assert_ok()
        .assert_json_path("ok", true);

    // 4. Revoking token immediately blocks phpMyAdmin access again
    let revoked = app
        .delete("/admin/database/session")
        .acting_as(&admin)
        .with_cookies_from(&activated)
        .await;
    revoked.assert_redirect();

    app.get("/admin/phpmyadmin/")
        .acting_as(&admin)
        .with_cookies_from(&revoked)
        .await
        .assert_redirect_to("/admin/database");

    let audit_count = AuditLog::query()
        .filter(
            AuditLog::action.eq("database.phpmyadmin_session_started")
                | AuditLog::action.eq("database.phpmyadmin_session_revoked"),
        )
        .count()
        .await?;
    assert_eq!(audit_count, 2);

    Ok(())
}

#[laravel::test]
async fn admin_dashboard_manual_scheduler_and_resend_reminders(
    app: Application,
) -> laravel::Result<()> {
    let admin = User::factory().super_admin().create().await?;
    let finance = User::factory().finance().create().await?;
    let customer = Customer::factory().create().await?;
    let pkg = Package::factory().create().await?;
    let router = MikrotikRouter::factory().create().await?;

    let today = billing::today_jakarta();
    let sub = create!(Subscription::factory() {
        customer: &customer,
        package: &pkg,
        router: &router,
        status: SubscriptionStatus::Active,
        next_billing_date: billing::add_days(today, 3),
    })
    .await?;

    // Unpaid H-3 (matches scheduled reminder)
    let inv_h3 = create!(Invoice::factory() {
        customer_id: customer.id,
        subscription_id: sub.id,
        billing_period_start: billing::add_days(today, 3),
        due_date: billing::add_days(today, 3),
        status: InvoiceStatus::Unpaid,
    })
    .await?;
    // Unpaid H-5 (does NOT match daily schedule, but MUST be sent on resend_all_reminders)
    let inv_h5 = create!(Invoice::factory() {
        customer_id: customer.id,
        subscription_id: sub.id,
        billing_period_start: billing::add_days(today, 5),
        due_date: billing::add_days(today, 5),
        status: InvoiceStatus::Unpaid,
    })
    .await?;
    // Overdue H+4 (does NOT match H+1 daily schedule, MUST be sent on resend_all_reminders)
    let inv_old_overdue = create!(Invoice::factory() {
        customer_id: customer.id,
        subscription_id: sub.id,
        billing_period_start: billing::add_days(today, -4),
        due_date: billing::add_days(today, -4),
        status: InvoiceStatus::Overdue,
    })
    .await?;
    // Paid invoice (must NEVER receive reminders)
    let _inv_paid = create!(Invoice::factory() {
        customer_id: customer.id,
        subscription_id: sub.id,
        billing_period_start: billing::add_days(today, -34),
        due_date: today,
        status: InvoiceStatus::Paid,
    })
    .await?;

    // 1. Dashboard exposes manual_scheduler counts & role capability
    app.get("/admin/dashboard")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Dashboard")
        .equals("manual_scheduler.can_run_network_tasks", true)
        .equals("manual_scheduler.due_reminders_today", 1)
        .equals("manual_scheduler.unpaid_and_overdue_total", 3);

    app.get("/admin/dashboard")
        .acting_as(&finance)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Dashboard")
        .equals("manual_scheduler.can_run_network_tasks", false);

    // 2. Manual trigger: scheduled reminders today -> only inv_h3 (reminder_h3)
    {
        let q = queue::fake();
        app.post("/admin/scheduler/run")
            .acting_as(&finance)
            .json(json!({ "task": "send_reminders" }))
            .await
            .assert_redirect();

        q.assert_pushed_times::<SendWhatsAppNotificationJob>(1);
        q.assert_pushed_where::<SendWhatsAppNotificationJob>(|job| {
            job.invoice_id == Some(inv_h3.id) && job.template_key == "reminder_h3"
        });
    }

    // 3. Manual trigger: resend_all_reminders -> all 3 unpaid/overdue invoices with right templates
    {
        let q = queue::fake();
        app.post("/admin/scheduler/run")
            .acting_as(&admin)
            .json(json!({ "task": "resend_all_reminders" }))
            .await
            .assert_redirect();

        q.assert_pushed_times::<SendWhatsAppNotificationJob>(3);
        q.assert_pushed_where::<SendWhatsAppNotificationJob>(|job| {
            job.invoice_id == Some(inv_h3.id) && job.template_key == "reminder_h3"
        });
        q.assert_pushed_where::<SendWhatsAppNotificationJob>(|job| {
            job.invoice_id == Some(inv_h5.id) && job.template_key == "reminder_h7"
        });
        q.assert_pushed_where::<SendWhatsAppNotificationJob>(|job| {
            job.invoice_id == Some(inv_old_overdue.id) && job.template_key == "invoice_overdue"
        });
    }

    // 4. Finance is forbidden from running network/isolation schedulers; SuperAdmin succeeds
    app.post("/admin/scheduler/run")
        .acting_as(&finance)
        .json(json!({ "task": "isolate_overdue" }))
        .await
        .assert_forbidden();

    {
        let _q = queue::fake();
        app.post("/admin/scheduler/run")
            .acting_as(&admin)
            .json(json!({ "task": "isolate_overdue" }))
            .await
            .assert_redirect();
    }

    // 5. Invalid task is rejected with 422
    app.post("/admin/scheduler/run")
        .acting_as(&admin)
        .json(json!({ "task": "unknown_task" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["task"]);

    // 6. Audit logs record manual scheduler runs
    let manual_runs = AuditLog::query()
        .filter(AuditLog::action.eq("manual_scheduler_run"))
        .count()
        .await?;
    assert_eq!(manual_runs, 3);

    // 7. Reminder template fallback for invoice_overdue renders invoice number & payment link
    let mut settings = CompanySetting::current().await?;
    update!(settings {
        wa_gateway_url: Some("https://gowa-reminder.test".to_string()),
        wa_device_id: Some("dev-rem".to_string()),
    })
    .await?;

    let http = client::fake().with(
        "gowa-reminder.test/send/message",
        json!({ "code": "SUCCESS", "message": "ok" }),
    );
    let sent = app::services::gowa::send_template_notification(
        &customer,
        "invoice_overdue",
        Some(&inv_old_overdue),
    )
    .await?;
    assert!(sent);
    http.assert_sent(|req| {
        let body = String::from_utf8_lossy(req.body()).to_string();
        body.contains(&inv_old_overdue.invoice_number) && body.contains("/bayar/")
    });

    Ok(())
}

#[laravel::test]
async fn isolate_overdue_respects_isolir_day_at_eod_and_next_day_without_extra_grace(
    _app: Application,
) -> laravel::Result<()> {
    use laravel::time::civil::Date;

    // Even when global grace_period_days = 3, explicit isolir_day = 19 must isolate on Dec 19 23:59 WIB / Dec 20
    let mut settings = CompanySetting::current().await?;
    update!(settings {
        default_due_days: 7,
        grace_period_days: 3,
    })
    .await?;

    let customer1 = Customer::factory().create().await?;
    let customer2 = Customer::factory().create().await?;
    let customer3 = Customer::factory().create().await?;
    let pkg = Package::factory().create().await?;
    let router = MikrotikRouter::factory().create().await?;

    let dec19 = Date::new(2026, 12, 19).unwrap();
    let dec20 = Date::new(2026, 12, 20).unwrap();
    let dec22 = Date::new(2026, 12, 22).unwrap();

    // Customer 1: Masa aktif 19 Des, isolir_day = 19, auto_isolate = true (the exact reported bug case)
    let sub_eod = create!(Subscription::factory() {
        customer: &customer1,
        package: &pkg,
        router: &router,
        status: SubscriptionStatus::Active,
        auto_isolate: true,
        billing_day: 19,
        isolir_day: Some(19),
        next_billing_date: dec19,
    })
    .await?;
    let inv_eod = billing::issue_invoice_for_subscription(&sub_eod)
        .await?
        .expect("invoice for sub_eod");
    assert_eq!(inv_eod.due_date, dec19);

    // Customer 2: Same (19 Des, isolir_day = 19) to test next-day morning catch-up (Dec 20 08:52 WIB)
    let sub_next_day = create!(Subscription::factory() {
        customer: &customer2,
        package: &pkg,
        router: &router,
        status: SubscriptionStatus::Active,
        auto_isolate: true,
        billing_day: 19,
        isolir_day: Some(19),
        next_billing_date: dec19,
    })
    .await?;
    let inv_next_day = billing::issue_invoice_for_subscription(&sub_next_day)
        .await?
        .expect("invoice for sub_next_day");
    assert_eq!(inv_next_day.due_date, dec19);

    // Customer 3: Masa aktif 19 Des, isolir_day = None (Follow Grace Period = 3 days -> isolir Dec 22 23:59)
    let sub_grace = create!(Subscription::factory() {
        customer: &customer3,
        package: &pkg,
        router: &router,
        status: SubscriptionStatus::Active,
        auto_isolate: true,
        billing_day: 19,
        isolir_day: None::<i16>,
        next_billing_date: dec19,
    })
    .await?;
    let inv_grace = billing::issue_invoice_for_subscription(&sub_grace)
        .await?
        .expect("invoice for sub_grace");
    // Due date equals Active Until (dec19), NOT dec19 + 7!
    assert_eq!(inv_grace.due_date, dec19);

    // 1. On Dec 19 daytime (not end-of-day): nobody is isolated yet, invoices stay Unpaid
    {
        let q = queue::fake();
        let isolated = console::billing::isolate_overdue_subscriptions_at(dec19, false).await?;
        assert_eq!(isolated, 0);
        q.assert_not_pushed::<MikrotikProvisioningJob>();
        assert_eq!(
            Subscription::find_or_fail(sub_eod.id).await?.status,
            SubscriptionStatus::Active
        );
        assert_eq!(
            Invoice::find_or_fail(inv_eod.id).await?.status,
            InvoiceStatus::Unpaid
        );
    }

    // 2. On Dec 19 23:59 WIB (is_end_of_day = true): sub_eod & sub_next_day ARE isolated & invoices Overdue;
    //    sub_grace invoice becomes Overdue but stays Active during 3-day grace period
    {
        let q = queue::fake();
        // Temporarily mark sub_next_day as auto_isolate = false so we can test Dec 20 morning separately on it
        let mut s2 = Subscription::find_or_fail(sub_next_day.id).await?;
        update!(s2 { auto_isolate: false }).await?;

        let isolated = console::billing::isolate_overdue_subscriptions_at(dec19, true).await?;
        assert_eq!(isolated, 1);

        assert_eq!(
            Subscription::find_or_fail(sub_eod.id).await?.status,
            SubscriptionStatus::Isolated
        );
        assert_eq!(
            Invoice::find_or_fail(inv_eod.id).await?.status,
            InvoiceStatus::Overdue
        );
        assert_eq!(
            Subscription::find_or_fail(sub_grace.id).await?.status,
            SubscriptionStatus::Active
        );
        assert_eq!(
            Invoice::find_or_fail(inv_grace.id).await?.status,
            InvoiceStatus::Overdue
        );
        q.assert_pushed_where::<MikrotikProvisioningJob>(|j| {
            j.subscription_id == sub_eod.id && j.action == "isolate"
        });
    }

    // 3. On Dec 20 morning (is_end_of_day = false): re-enable sub_next_day with Unpaid invoice ->
    //    immediately isolated AND invoice marked Overdue (catch-up without waiting for Dec 20 23:59!)
    {
        let q = queue::fake();
        let mut s2 = Subscription::find_or_fail(sub_next_day.id).await?;
        update!(s2 { auto_isolate: true }).await?;
        let mut i2 = Invoice::find_or_fail(inv_next_day.id).await?;
        update!(i2 { status: InvoiceStatus::Unpaid }).await?;

        let isolated = console::billing::isolate_overdue_subscriptions_at(dec20, false).await?;
        assert_eq!(isolated, 1);

        assert_eq!(
            Subscription::find_or_fail(sub_next_day.id).await?.status,
            SubscriptionStatus::Isolated
        );
        assert_eq!(
            Invoice::find_or_fail(inv_next_day.id).await?.status,
            InvoiceStatus::Overdue
        );
        // sub_grace still in 3-day grace period on Dec 20
        assert_eq!(
            Subscription::find_or_fail(sub_grace.id).await?.status,
            SubscriptionStatus::Active
        );
        q.assert_pushed_where::<MikrotikProvisioningJob>(|j| {
            j.subscription_id == sub_next_day.id && j.action == "isolate"
        });
    }

    // 4. On Dec 22 23:59 WIB (end of 3-day grace period): sub_grace is isolated
    {
        let q = queue::fake();
        let isolated = console::billing::isolate_overdue_subscriptions_at(dec22, true).await?;
        assert_eq!(isolated, 1);
        assert_eq!(
            Subscription::find_or_fail(sub_grace.id).await?.status,
            SubscriptionStatus::Isolated
        );
        q.assert_pushed_where::<MikrotikProvisioningJob>(|j| {
            j.subscription_id == sub_grace.id && j.action == "isolate"
        });
    }

    Ok(())
}


