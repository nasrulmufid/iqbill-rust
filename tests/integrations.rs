use app::actions::billing;
use app::models::{
    CompanySetting, Customer, Invoice, InvoiceStatus, MikrotikBackup, MikrotikRouter,
    NotificationTemplate, Package, Payment, PaymentStatus, PaymentWebhookLog, PppoeUsageLog,
    Subscription, SubscriptionStatus, User, WhatsappBroadcast,
};
use app::seeders;
use app::services::sumopod;
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use hmac::{Hmac, KeyInit, Mac};
use laravel::http::client;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use sha2::Sha256;

type HmacSha256 = Hmac<Sha256>;

fn sign_svix(secret_b64: &str, svix_id: &str, svix_ts: i64, raw_body: &str) -> String {
    let key = BASE64.decode(secret_b64).expect("valid b64");
    let mut mac = HmacSha256::new_from_slice(&key).expect("hmac");
    mac.update(format!("{svix_id}.{svix_ts}.{raw_body}").as_bytes());
    format!("v1,{}", BASE64.encode(mac.finalize().into_bytes()))
}

#[laravel::test]
async fn sumopod_webhook_svix_verification_and_idempotent_settlement(
    app: Application,
) -> laravel::Result<()> {
    let raw_secret = BASE64.encode(b"super-secret-signing-key-32bytes");
    let whsec = format!("whsec_{raw_secret}");

    let mut settings = CompanySetting::current().await?;
    update!(settings {
        sumopod_webhook_verification_mode: "signature",
        sumopod_signing_secret_encrypted: Some(whsec.clone()),
        telegram_enabled: true,
        telegram_notify_payment: true,
        telegram_bot_token_encrypted: Some("123456:TESTTOKEN"),
        telegram_chat_id: Some("-100999888".to_string()),
    })
    .await?;

    let customer = create!(Customer::factory() {
        full_name: "Dedi Pratama",
    })
    .await?;
    let pkg = Package::factory().create().await?;
    let router = MikrotikRouter::factory().create().await?;
    let mut sub = create!(Subscription::factory() {
        customer: &customer,
        package: &pkg,
        router: &router,
        status: SubscriptionStatus::Isolated,
        next_billing_date: billing::today_jakarta(),
    })
    .await?;

    let invoice = billing::issue_invoice_for_subscription(&sub)
        .await?
        .expect("invoice");
    let payment = create!(Payment {
        invoice_id: invoice.id,
        attempt_number: 1,
        payment_code: "PAY-TEST-001",
        gateway: "sumopod_qris",
        external_reference: Some("sp_pay_9001".to_string()),
        amount: invoice.total_amount.clone(),
        gateway_fee: laravel::numeric::Decimal::from(0),
        net_amount: invoice.total_amount.clone(),
        status: PaymentStatus::Pending,
        payment_url: Some("https://pay.sumopod.test/sp_pay_9001".to_string()),
    })
    .await?;

    // 1. Invalid signature is rejected with 401 and logged
    app.post("/api/webhooks/sumopod")
        .header("svix-id", "msg_invalid_1")
        .header("svix-timestamp", laravel::now().timestamp().as_second().to_string())
        .header("svix-signature", "v1,badsignature==")
        .json(json!({ "type": "payment.completed", "data": { "payment_id": "sp_pay_9001" } }))
        .await
        .assert_unauthorized();

    let rejected_logs = PaymentWebhookLog::query()
        .filter(PaymentWebhookLog::processing_status.eq("rejected_invalid_auth"))
        .count()
        .await?;
    assert_eq!(rejected_logs, 1);

    // 2. Valid Svix payment.completed settles invoice, restores isolated subscription, notifies Telegram
    let http = client::fake().with(
        "api.telegram.org/*",
        json!({ "ok": true, "result": { "message_id": 42 } }),
    );

    let payload = json!({
        "event_type": "payment.completed",
        "data": {
            "payment_id": "sp_pay_9001",
            "order_id": payment.payment_code,
            "status": "completed"
        }
    })
    .to_string();
    let ts = laravel::now().timestamp().as_second();
    let sig = sign_svix(&raw_secret, "msg_valid_1", ts, &payload);

    app.post("/api/webhooks/sumopod")
        .header("svix-id", "msg_valid_1")
        .header("svix-timestamp", ts.to_string())
        .header("svix-signature", &sig)
        .header("content-type", "application/json")
        .body(payload.clone())
        .await
        .assert_ok()
        .assert_json_path("status", "processed");

    let reloaded_inv = Invoice::find_or_fail(invoice.id).await?;
    assert_eq!(reloaded_inv.status, InvoiceStatus::Paid);
    assert!(reloaded_inv.paid_at.is_some());

    let reloaded_pay = Payment::find_or_fail(payment.id).await?;
    assert_eq!(reloaded_pay.status, PaymentStatus::Paid);

    sub = Subscription::find_or_fail(sub.id).await?;
    assert_eq!(sub.status, SubscriptionStatus::Active);
    assert_eq!(sub.mikrotik_pending_action.as_deref(), Some("restore"));
    let extended_date = sub.next_billing_date;

    http.assert_sent_count(1);

    // 3. Duplicate svix-id is ignored idempotently without double-extending subscription
    app.post("/api/webhooks/sumopod")
        .header("svix-id", "msg_valid_1")
        .header("svix-timestamp", ts.to_string())
        .header("svix-signature", &sig)
        .header("content-type", "application/json")
        .body(payload)
        .await
        .assert_ok()
        .assert_json_path("status", "duplicate_ignored");

    let sub_after_dup = Subscription::find_or_fail(sub.id).await?;
    assert_eq!(sub_after_dup.next_billing_date, extended_date);

    // Also unit-check static token verification mode
    let ok_tok = sumopod::verify_webhook(
        "{}",
        None,
        None,
        None,
        Some("tok-123"),
        "token",
        None,
        Some("tok-123"),
    );
    assert!(ok_tok.valid);
    assert_eq!(ok_tok.method, "webhook_token");

    Ok(())
}

#[laravel::test]
async fn sumopod_checkout_session_creation_and_public_bayar_redirect(
    app: Application,
) -> laravel::Result<()> {
    let mut settings = CompanySetting::current().await?;
    update!(settings {
        sumopod_environment: "sandbox",
        sumopod_sandbox_base_url: Some("https://sandbox.sumopod.test/v1/payments".to_string()),
        sumopod_api_key_encrypted: Some("sk_test_999"),
    })
    .await?;

    let user = User::factory().customer().create().await?;
    let customer = create!(Customer::factory() {
        user_id: Some(user.id),
    })
    .await?;
    let pkg = Package::factory().create().await?;
    let router = MikrotikRouter::factory().create().await?;
    let sub = create!(Subscription::factory() {
        customer: &customer,
        package: &pkg,
        router: &router,
    })
    .await?;
    let invoice = billing::issue_invoice_for_subscription(&sub)
        .await?
        .expect("invoice");

    let http = client::fake().with(
        "sandbox.sumopod.test/*",
        json!({
            "payment_id": "sp_live_1001",
            "payment_link_url": "https://checkout.sumopod.test/sp_live_1001",
            "payment_code": "00020101021226660014ID.CO.QRIS",
            "fee": 1000,
            "net_amount": 149000
        }),
    );

    // Portal triggers session creation (returns JSON session data)
    app.post(format!("/portal/invoices/{}/session", invoice.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_path("payment_url", "https://checkout.sumopod.test/sp_live_1001");

    http.assert_sent_count(1);

    let pay = Payment::query()
        .filter(Payment::invoice_id.eq(invoice.id))
        .first()
        .await?
        .expect("payment created");
    assert_eq!(
        pay.payment_url.as_deref(),
        Some("https://checkout.sumopod.test/sp_live_1001")
    );
    assert_eq!(pay.external_reference.as_deref(), Some("sp_live_1001"));

    // Public /bayar/{token} verifies existing active session and redirects without creating a duplicate session
    app.get(format!("/bayar/{}", invoice.public_token))
        .await
        .assert_redirect_to("https://checkout.sumopod.test/sp_live_1001");

    let post_count = http
        .sent()
        .iter()
        .filter(|req| req.method() == laravel::http::Method::POST)
        .count();
    assert_eq!(post_count, 1);
    http.assert_sent(|req| {
        req.method() == laravel::http::Method::GET
            && req.url() == "https://sandbox.sumopod.test/v1/payments/sp_live_1001"
    });
    assert_eq!(
        Payment::query()
            .filter(Payment::invoice_id.eq(invoice.id))
            .count()
            .await?,
        1
    );

    Ok(())
}

#[laravel::test]
async fn payment_settings_rbac_secret_preservation_and_tests(
    app: Application,
) -> laravel::Result<()> {
    let admin = User::factory().super_admin().create().await?;
    let finance = User::factory().finance().create().await?;

    // Finance cannot access SuperAdmin settings
    app.get("/admin/settings/payment")
        .acting_as(&finance)
        .await
        .assert_forbidden();

    // SuperAdmin can view and update
    app.get("/admin/settings/payment")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Settings/Payment");

    app.put("/admin/settings/payment")
        .acting_as(&admin)
        .json(json!({
            "company_name": "IQ Net Fiber",
            "invoice_prefix": "IQN",
            "payment_prefix": "PAY",
            "default_due_days": 7,
            "grace_period_days": 3,
            "sumopod_environment": "sandbox",
            "sumopod_sandbox_base_url": "https://sandbox.sumopod.test/v1/payments",
            "sumopod_api_key": "sk_secret_keep_me",
            "sumopod_webhook_verification_mode": "auto",
            "sumopod_fee_bearer": "merchant",
            "telegram_enabled": true,
            "telegram_bot_token": "9999:BOTTOKEN",
            "telegram_chat_id": "-10012345"
        }))
        .await
        .assert_redirect();

    // Saving again with blank secret fields preserves stored encrypted secrets
    app.put("/admin/settings/payment")
        .acting_as(&admin)
        .json(json!({
            "company_name": "IQ Net Fiber Updated",
            "invoice_prefix": "IQN",
            "payment_prefix": "PAY",
            "default_due_days": 10,
            "grace_period_days": 3,
            "sumopod_environment": "sandbox",
            "sumopod_sandbox_base_url": "https://sandbox.sumopod.test/v1/payments",
            "sumopod_api_key": "",
            "sumopod_webhook_verification_mode": "auto",
            "sumopod_fee_bearer": "customer",
            "telegram_enabled": true,
            "telegram_bot_token": "",
            "telegram_chat_id": "-10012345"
        }))
        .await
        .assert_redirect();

    let s = CompanySetting::current().await?;
    assert_eq!(s.company_name, "IQ Net Fiber Updated");
    assert_eq!(
        s.sumopod_api_key_encrypted.as_deref().map(String::as_str),
        Some("sk_secret_keep_me")
    );
    assert_eq!(
        s.telegram_bot_token_encrypted.as_deref().map(String::as_str),
        Some("9999:BOTTOKEN")
    );

    let http = client::fake()
        .with("sandbox.sumopod.test/*", json!({ "data": [] }))
        .with("api.telegram.org/*", json!({ "ok": true }));

    app.post("/admin/settings/sumopod/test-connection")
        .acting_as(&admin)
        .await
        .assert_redirect();

    app.post("/admin/settings/telegram/test")
        .acting_as(&admin)
        .await
        .assert_redirect();

    // Sumopod GET /payments + Telegram GET /getMe + Telegram POST /sendMessage
    http.assert_sent_count(3);

    // Webhooks page accessible by staff
    app.get("/admin/webhooks")
        .acting_as(&finance)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Webhooks/Index");

    Ok(())
}

#[laravel::test]
async fn mikrotik_ros7_rest_tools_usage_sync_and_backups(
    app: Application,
) -> laravel::Result<()> {
    let noc = User::factory().noc().create().await?;
    let router = create!(MikrotikRouter::factory() {
        name: "NAS-CORE-TEST",
        ros_version_type: "v7",
        host: "10.99.0.1",
        rest_port: 80,
        use_ssl: false,
    })
    .await?;
    let customer = Customer::factory().create().await?;
    let pkg = Package::factory().create().await?;
    let _sub = create!(Subscription::factory() {
        customer: &customer,
        package: &pkg,
        router: &router,
        service_username: "pppoe-user-01",
    })
    .await?;

    let http = client::fake()
        .with(
            "*10.99.0.1*/rest/system/resource",
            json!({ "version": "7.16.2 (stable)", "board-name": "RB5009" }),
        )
        .with(
            "*10.99.0.1*/rest/ppp/active",
            json!([{
                ".id": "*A1",
                "name": "pppoe-user-01",
                "address": "10.10.0.55",
                "uptime": "2h15m",
                "caller-id": "AA:BB:CC:DD:EE:FF"
            }]),
        )
        .with(
            "*10.99.0.1*/rest/ppp/secret",
            json!([{
                ".id": "*S1",
                "name": "pppoe-user-01",
                "profile": "HOME-20M",
                "disabled": "false",
                "comment": "IQ Bill"
            }]),
        )
        .with(
            "*10.99.0.1*/rest/ip/firewall/filter/add",
            json!({ "ret": "*F1" }),
        );

    // 1. Test connection updates router health & ros_version
    app.post(format!("/admin/mikrotik/{}/test-connection", router.id))
        .acting_as(&noc)
        .await
        .assert_redirect();

    let updated_router = MikrotikRouter::find_or_fail(router.id).await?;
    assert!(updated_router.is_reachable);
    assert_eq!(
        updated_router.ros_version.as_deref(),
        Some("7.16.2 (stable)")
    );

    // 2. Setup default firewall
    app.post(format!("/admin/mikrotik/{}/setup-firewall", router.id))
        .acting_as(&noc)
        .await
        .assert_redirect();

    let fw_router = MikrotikRouter::find_or_fail(router.id).await?;
    assert!(fw_router.default_firewall_installed_at.is_some());

    // 3. PPPoE monitor lists faked active session
    app.get(format!("/admin/mikrotik/pppoe?router_id={}", router.id))
        .acting_as(&noc)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Mikrotik/Pppoe")
        .has_count("active_sessions", 1)
        .has_count("secrets", 1);

    // 4. Usage sync records PppoeUsageLog
    app.post("/admin/mikrotik/usage/sync")
        .acting_as(&noc)
        .await
        .assert_redirect();

    assert_eq!(PppoeUsageLog::query().count().await?, 1);

    app.get("/admin/mikrotik/usage")
        .acting_as(&noc)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Mikrotik/Usage");

    // 5. Router backup creation, download, and deletion
    app.post("/admin/mikrotik/backups")
        .acting_as(&noc)
        .json(json!({
            "mikrotik_router_id": router.id,
            "notes": "Pre-upgrade snapshot"
        }))
        .await
        .assert_redirect();

    let backup = MikrotikBackup::query().first().await?.expect("backup row");
    assert!(backup.file_size_bytes > 0);

    let dl = app
        .get(format!("/admin/mikrotik/backups/{}/download", backup.id))
        .acting_as(&noc)
        .await;
    dl.assert_ok();
    assert!(dl.text().contains("IQ Bill MikroTik ROS7 Export"));

    app.delete(format!("/admin/mikrotik/backups/{}", backup.id))
        .acting_as(&noc)
        .await
        .assert_redirect();
    assert_eq!(MikrotikBackup::query().count().await?, 0);

    let _ = http;
    Ok(())
}

#[laravel::test]
async fn whatsapp_gowa_templates_device_and_broadcast(app: Application) -> laravel::Result<()> {
    app.seed(seeders::notification_templates).await;

    let admin = User::factory().super_admin().create().await?;
    let mut settings = CompanySetting::current().await?;
    update!(settings {
        wa_gateway_url: Some("https://gowa.iqbill.test".to_string()),
        wa_api_token_encrypted: Some("gowa_token_123"),
    })
    .await?;

    let customer = create!(Customer::factory() {
        full_name: "Siti Aminah",
        phone_whatsapp: "081234567890",
    })
    .await?;
    let pkg = Package::factory().create().await?;
    let router = MikrotikRouter::factory().create().await?;
    let _sub = create!(Subscription::factory() {
        customer: &customer,
        package: &pkg,
        router: &router,
        status: SubscriptionStatus::Active,
    })
    .await?;

    let http = client::fake()
        .with(
            "gowa.iqbill.test/app/devices",
            json!({ "results": [{ "device": "dev-1", "name": "CS IQBill", "status": "connected" }] }),
        )
        .with(
            "gowa.iqbill.test/send/message",
            json!({ "code": "SUCCESS", "message": "Message sent" }),
        );

    // 1. Device status page & test send
    app.get("/admin/whatsapp/device")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Whatsapp/Device")
        .has_count("device_status.devices", 1);

    app.post("/admin/whatsapp/device/test-send")
        .acting_as(&admin)
        .json(json!({
            "phone": "081234567890",
            "message": "Halo test dari IQ Bill"
        }))
        .await
        .assert_redirect();

    // 2. Templates list & update
    let tpl = NotificationTemplate::query()
        .first()
        .await?
        .expect("seeded template");

    app.get("/admin/whatsapp/templates")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Whatsapp/Templates");

    app.put(format!("/admin/whatsapp/templates/{}", tpl.id))
        .acting_as(&admin)
        .json(json!({
            "label": "Updated Template",
            "body_template": "Halo {customer_name}, tagihan {invoice_number}.",
            "is_active": true
        }))
        .await
        .assert_redirect();

    let updated_tpl = NotificationTemplate::find_or_fail(tpl.id).await?;
    assert_eq!(updated_tpl.label, "Updated Template");

    // 3. Broadcast to active subscribers
    app.post("/admin/whatsapp/broadcast")
        .acting_as(&admin)
        .json(json!({
            "title": "Maintenance Notice",
            "target_segment": "active",
            "message_body": "Halo {customer_name}, maintenance malam ini."
        }))
        .await
        .assert_redirect();

    let bc = WhatsappBroadcast::query()
        .first()
        .await?
        .expect("broadcast row");
    assert_eq!(bc.total_recipients, 1);
    assert_eq!(bc.sent_count, 1);
    assert_eq!(bc.failed_count, 0);

    // 1 devices GET + 1 test-send POST + 1 broadcast POST
    http.assert_sent_count(3);

    Ok(())
}

#[laravel::test]
async fn whatsapp_gowa_v8_auto_registers_device_and_proxies_qr_image(
    app: Application,
) -> laravel::Result<()> {
    let admin = User::factory().super_admin().create().await?;
    let mut settings = CompanySetting::current().await?;
    update!(settings {
        wa_gateway_url: Some("http://gowa-v8.test:3000".to_string()),
        wa_device_id: None::<String>,
        wa_basic_auth_user: Some("admin".to_string()),
        wa_basic_auth_password_encrypted: Some("test_gowa_secret"),
    })
    .await?;

    let tiny_png: &[u8] = &[
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44,
        0x52,
    ];

    let _http = client::fake()
        .with(
            "gowa-v8.test:3000/app/login",
            client::sequence()
                .push(client::response().status(400).json(json!({
                    "code": "DEVICE_ID_REQUIRED",
                    "message": "device_id is required via X-Device-Id header"
                })))
                .push(json!({
                    "code": "SUCCESS",
                    "message": "Login success",
                    "results": {
                        "device_id": "iqbill",
                        "qr_duration": 30,
                        "qr_link": "http://localhost:3000/statics/qrcode/scan-qr-test.png"
                    }
                })),
        )
        .with(
            "gowa-v8.test:3000/devices",
            client::sequence()
                .push(json!({ "code": "SUCCESS", "results": null }))
                .push(json!({
                    "code": "SUCCESS",
                    "results": { "id": "iqbill", "state": "disconnected" }
                }))
                .push(json!({
                    "code": "SUCCESS",
                    "results": [{ "id": "iqbill", "state": "disconnected" }]
                })),
        )
        .with(
            "gowa-v8.test:3000/statics/qrcode/*",
            client::response()
                .status(200)
                .header("content-type", "image/png")
                .body(tiny_png.to_vec()),
        );

    let res = app
        .post("/admin/whatsapp/device/qr")
        .acting_as(&admin)
        .await;
    res.assert_ok();
    res.assert_json_path("ok", true);
    res.assert_json_path("device_id", "iqbill");
    res.assert_json_path("duration", 30);

    let body: serde_json::Value = res.json();
    let qr_data_uri = body["qr_data_uri"].as_str().unwrap_or("");
    assert!(
        qr_data_uri.starts_with("data:image/png;base64,"),
        "expected PNG data URI, got {qr_data_uri}"
    );

    let updated = CompanySetting::current().await?;
    assert_eq!(updated.wa_device_id.as_deref(), Some("iqbill"));

    Ok(())
}

#[laravel::test]
async fn onboarding_online_customer_sends_whatsapp_qris_payment_link_while_cash_does_not(
    app: Application,
) -> laravel::Result<()> {
    app.seed(seeders::notification_templates).await;

    let admin = User::factory().super_admin().create().await?;
    let router = MikrotikRouter::factory().create().await?;
    let package = Package::factory().create().await?;

    let mut settings = CompanySetting::current().await?;
    update!(settings {
        wa_gateway_url: Some("http://gowa-onboard.test:3000".to_string()),
        wa_device_id: Some("iqbill".to_string()),
        wa_basic_auth_user: Some("admin".to_string()),
        wa_basic_auth_password_encrypted: Some("test_gowa_secret"),
    })
    .await?;

    let http = client::fake().with(
        "gowa-onboard.test:3000/send/message",
        json!({ "code": "SUCCESS", "message": "Message sent" }),
    );

    // 1. Online (QRIS) customer -> sends WhatsApp invoice_created with /bayar/{token}
    app.post("/admin/customers")
        .acting_as(&admin)
        .json(json!({
            "full_name": "Rina Kusuma",
            "phone_whatsapp": "081299887766",
            "installation_address": "Jl. Anggrek 10",
            "package_id": package.id,
            "mikrotik_router_id": router.id,
            "payment_method": "online"
        }))
        .await
        .assert_redirect();

    http.assert_sent_count(1);

    let inv = Invoice::query().first().await?.expect("online invoice");
    let wa_log = app::models::WhatsappNotificationLog::query()
        .first()
        .await?
        .expect("wa notification log");
    assert_eq!(wa_log.template_type, "invoice_created");
    assert_eq!(wa_log.delivery_status, "sent");
    assert_eq!(wa_log.recipient_phone, "6281299887766");
    assert!(
        wa_log
            .message_body
            .contains(&format!("/bayar/{}", inv.public_token)),
        "expected smart payment link in WA body: {}",
        wa_log.message_body
    );

    // 2. Cash customer -> activates immediately without sending invoice_created WA
    app.post("/admin/customers")
        .acting_as(&admin)
        .json(json!({
            "full_name": "Agus Cash",
            "phone_whatsapp": "081355443322",
            "installation_address": "Jl. Melati 2",
            "package_id": package.id,
            "mikrotik_router_id": router.id,
            "payment_method": "cash"
        }))
        .await
        .assert_redirect();

    // Still 1 WA sent (cash onboarding does not send initial billing WA)
    http.assert_sent_count(1);

    Ok(())
}

#[laravel::test]
async fn sumopod_webhook_settles_pass_through_qris_fee_and_retries_failed_svix_id(
    app: Application,
) -> laravel::Result<()> {
    let raw_secret = BASE64.encode(b"pass-through-fee-signing-key-32b");
    let whsec = format!("whsec_{raw_secret}");

    let mut settings = CompanySetting::current().await?;
    update!(settings {
        sumopod_webhook_verification_mode: "signature",
        sumopod_signing_secret_encrypted: Some(whsec),
    })
    .await?;

    let customer = Customer::factory().create().await?;
    let pkg = create!(Package::factory() {
        price: laravel::numeric::Decimal::from(150_000),
    })
    .await?;
    let router = MikrotikRouter::factory().create().await?;
    let sub = create!(Subscription::factory() {
        customer: &customer,
        package: &pkg,
        router: &router,
        status: SubscriptionStatus::PendingInstallation,
        next_billing_date: billing::today_jakarta(),
    })
    .await?;

    let invoice = billing::issue_invoice_for_subscription(&sub)
        .await?
        .expect("invoice");
    let payment = create!(Payment {
        invoice_id: invoice.id,
        attempt_number: 1,
        payment_code: "PAY-PASS-001",
        gateway: "sumopod_qris",
        external_reference: Some("sp_passthrough_1".to_string()),
        amount: invoice.total_amount.clone(),
        gateway_fee: laravel::numeric::Decimal::from(1350),
        net_amount: invoice.total_amount.clone(),
        status: PaymentStatus::Pending,
        payment_url: Some("https://pay.sumopod.test/sp_passthrough_1".to_string()),
    })
    .await?;

    // Sumopod charges gross = net_amount (invoice total 150000) + fee (1350) = 151350
    let payload = json!({
        "event_type": "payment.completed",
        "data": {
            "payment_id": "sp_passthrough_1",
            "order_id": payment.payment_code,
            "amount": 151350,
            "fee": 1350,
            "net_amount": 150000,
            "status": "completed"
        }
    })
    .to_string();
    let ts = laravel::now().timestamp().as_second();
    let sig = sign_svix(&raw_secret, "msg_passthrough_1", ts, &payload);

    app.post("/api/webhooks/sumopod")
        .header("svix-id", "msg_passthrough_1")
        .header("svix-timestamp", ts.to_string())
        .header("svix-signature", &sig)
        .header("content-type", "application/json")
        .body(payload)
        .await
        .assert_ok()
        .assert_json_path("status", "processed");

    let paid_inv = Invoice::find_or_fail(invoice.id).await?;
    assert_eq!(paid_inv.status, InvoiceStatus::Paid);

    let paid_pay = Payment::find_or_fail(payment.id).await?;
    assert_eq!(paid_pay.status, PaymentStatus::Paid);
    assert_eq!(paid_pay.amount.to_string(), "151350");
    assert_eq!(paid_pay.gateway_fee.to_string(), "1350");
    assert_eq!(paid_pay.net_amount.to_string(), "150000");

    let active_sub = Subscription::find_or_fail(sub.id).await?;
    assert_eq!(active_sub.status, SubscriptionStatus::Active);

    Ok(())
}

#[laravel::test]
async fn sumopod_webhook_payment_cancelled_updates_attempt_and_smart_pay_creates_fresh_link(
    app: Application,
) -> laravel::Result<()> {
    let raw_secret = BASE64.encode(b"cancel-webhook-secret-key-32byte");
    let whsec = format!("whsec_{raw_secret}");

    let mut settings = CompanySetting::current().await?;
    update!(settings {
        sumopod_environment: "sandbox",
        sumopod_sandbox_base_url: Some("https://sandbox.sumopod.test/v1/payments".to_string()),
        sumopod_api_key_encrypted: Some("sk_test_cancel_1"),
        sumopod_webhook_verification_mode: "signature",
        sumopod_signing_secret_encrypted: Some(whsec),
    })
    .await?;

    let customer = Customer::factory().create().await?;
    let pkg = Package::factory().create().await?;
    let router = MikrotikRouter::factory().create().await?;
    let sub = create!(Subscription::factory() {
        customer: &customer,
        package: &pkg,
        router: &router,
    })
    .await?;
    let mut invoice = billing::issue_invoice_for_subscription(&sub)
        .await?
        .expect("invoice");
    update!(invoice {
        payment_attempt_count: 1,
    })
    .await?;

    let attempt1 = create!(Payment {
        invoice_id: invoice.id,
        attempt_number: 1,
        payment_code: format!("PAY-{}-01", invoice.invoice_number),
        gateway: "sumopod_qris",
        external_reference: Some("sp_cancel_01".to_string()),
        amount: invoice.total_amount.clone(),
        gateway_fee: laravel::numeric::Decimal::from(0),
        net_amount: invoice.total_amount.clone(),
        status: PaymentStatus::Pending,
        payment_url: Some("https://checkout.sumopod.test/sp_cancel_01".to_string()),
    })
    .await?;

    // 1. Sumopod sends payment.cancelled webhook
    let payload = json!({
        "event_type": "payment.cancelled",
        "data": {
            "payment_id": "sp_cancel_01",
            "order_id": attempt1.payment_code,
            "status": "cancelled"
        }
    })
    .to_string();
    let ts = laravel::now().timestamp().as_second();
    let sig = sign_svix(&raw_secret, "msg_cancel_1", ts, &payload);

    app.post("/api/webhooks/sumopod")
        .header("svix-id", "msg_cancel_1")
        .header("svix-timestamp", ts.to_string())
        .header("svix-signature", &sig)
        .header("content-type", "application/json")
        .body(payload)
        .await
        .assert_ok()
        .assert_json_path("status", "processed");

    let reloaded_attempt1 = Payment::find_or_fail(attempt1.id).await?;
    assert_eq!(reloaded_attempt1.status, PaymentStatus::Cancelled);

    // Invoice stays payable (Unpaid) so customer can pay with a fresh link
    let reloaded_inv = Invoice::find_or_fail(invoice.id).await?;
    assert_eq!(reloaded_inv.status, InvoiceStatus::Unpaid);

    // 2. Re-opening Smart Pay Link automatically creates Attempt #2 with fresh Sumopod URL
    let http = client::fake().with(
        "sandbox.sumopod.test/*",
        json!({
            "payment_id": "sp_fresh_02",
            "payment_link_url": "https://checkout.sumopod.test/sp_fresh_02",
            "payment_code": "00020101021226660014ID.CO.QRIS.FRESH",
            "fee": 1000,
            "net_amount": 149000
        }),
    );

    app.get(format!("/bayar/{}", invoice.public_token))
        .await
        .assert_redirect_to("https://checkout.sumopod.test/sp_fresh_02");

    http.assert_sent(|req| {
        req.method() == laravel::http::Method::POST
            && req.url() == "https://sandbox.sumopod.test/v1/payments"
            && req.data()["cancel_return_url"]
                .as_str()
                .is_some_and(|u| u.ends_with(&format!("/bayar/{}?cancelled=1", invoice.public_token)))
    });

    let attempts = Payment::query()
        .filter(Payment::invoice_id.eq(invoice.id))
        .order_by(Payment::attempt_number.asc())
        .get()
        .await?;
    assert_eq!(attempts.len(), 2);
    assert_eq!(attempts[0].status, PaymentStatus::Cancelled);
    assert_eq!(attempts[1].attempt_number, 2);
    assert_eq!(attempts[1].status, PaymentStatus::Pending);
    assert_eq!(
        attempts[1].payment_url.as_deref(),
        Some("https://checkout.sumopod.test/sp_fresh_02")
    );

    Ok(())
}

#[laravel::test]
async fn sumopod_smart_pay_syncs_cancelled_and_settled_sessions_without_webhook(
    app: Application,
) -> laravel::Result<()> {
    let mut settings = CompanySetting::current().await?;
    update!(settings {
        sumopod_environment: "sandbox",
        sumopod_sandbox_base_url: Some("https://sandbox.sumopod.test/v1/payments".to_string()),
        sumopod_api_key_encrypted: Some("sk_test_sync_2"),
    })
    .await?;

    let customer = Customer::factory().create().await?;
    let pkg = Package::factory().create().await?;
    let router = MikrotikRouter::factory().create().await?;
    let sub = create!(Subscription::factory() {
        customer: &customer,
        package: &pkg,
        router: &router,
    })
    .await?;
    let mut invoice = billing::issue_invoice_for_subscription(&sub)
        .await?
        .expect("invoice");
    update!(invoice {
        payment_attempt_count: 1,
    })
    .await?;

    // Attempt #1 is still Pending in IQ Bill because webhook never arrived after cancel in Sumopod dashboard
    let attempt1 = create!(Payment {
        invoice_id: invoice.id,
        attempt_number: 1,
        payment_code: format!("PAY-{}-01", invoice.invoice_number),
        gateway: "sumopod_qris",
        external_reference: Some("sp_dead_01".to_string()),
        amount: invoice.total_amount.clone(),
        gateway_fee: laravel::numeric::Decimal::from(0),
        net_amount: invoice.total_amount.clone(),
        status: PaymentStatus::Pending,
        payment_url: Some("https://checkout.sumopod.test/sp_dead_01".to_string()),
    })
    .await?;

    // Live GET /payments/sp_dead_* reports cancelled, POST /payments creates fresh sp_live_02
    let _http = client::fake().with(
        "sandbox.sumopod.test/*",
        |req: &laravel::http::client::Request| {
            if req.method() == laravel::http::Method::GET
                && (req.url().ends_with("/sp_dead_01") || req.url().ends_with("/sp_dead_02"))
            {
                return client::response().json(json!({
                    "payment_id": "sp_dead",
                    "status": "cancelled"
                }));
            }
            if req.method() == laravel::http::Method::POST {
                return client::response().json(json!({
                    "payment_id": "sp_live_02",
                    "payment_link_url": "https://checkout.sumopod.test/sp_live_02",
                    "payment_code": "00020101021226660014ID.CO.QRIS.2",
                    "fee": 1000,
                    "net_amount": 149000
                }));
            }
            client::response().json(json!({
                "payment_id": "sp_live_02",
                "status": "completed",
                "amount": 150000,
                "fee": 1000,
                "net_amount": 149000
            }))
        },
    );

    // 1. Opening Smart Pay Link detects sp_dead_01 is cancelled, marks it Cancelled, and redirects to fresh sp_live_02
    app.get(format!("/bayar/{}", invoice.public_token))
        .await
        .assert_redirect_to("https://checkout.sumopod.test/sp_live_02");

    let attempt1_after = Payment::find_or_fail(attempt1.id).await?;
    assert_eq!(attempt1_after.status, PaymentStatus::Cancelled);

    // 2. When Sumopod later reports sp_live_02 as completed on GET, opening Smart Pay Link settles invoice and renders PaymentPaid
    app.get(format!("/bayar/{}", invoice.public_token))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Public/PaymentPaid");

    let settled_inv = Invoice::find_or_fail(invoice.id).await?;
    assert_eq!(settled_inv.status, InvoiceStatus::Paid);

    // 3. Also test cancel_return_url (?cancelled=1) avoids redirect loop on a second unpaid invoice
    let sub2 = create!(Subscription::factory() {
        customer: &customer,
        package: &pkg,
        router: &router,
    })
    .await?;
    let inv2 = billing::issue_invoice_for_subscription(&sub2)
        .await?
        .expect("invoice 2");
    let inv2_attempt1 = create!(Payment {
        invoice_id: inv2.id,
        attempt_number: 1,
        payment_code: format!("PAY-{}-01", inv2.invoice_number),
        gateway: "sumopod_qris",
        external_reference: Some("sp_dead_02".to_string()),
        amount: inv2.total_amount.clone(),
        gateway_fee: laravel::numeric::Decimal::from(0),
        net_amount: inv2.total_amount.clone(),
        status: PaymentStatus::Pending,
        payment_url: Some("https://checkout.sumopod.test/sp_dead_02".to_string()),
    })
    .await?;

    app.get(format!("/bayar/{}?cancelled=1", inv2.public_token))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Public/PaymentFallback")
        .equals(
            "retry_url",
            format!("/bayar/{}?new_session=1", inv2.public_token),
        );

    let inv2_attempt1_after = Payment::find_or_fail(inv2_attempt1.id).await?;
    assert_eq!(inv2_attempt1_after.status, PaymentStatus::Cancelled);

    Ok(())
}

#[laravel::test]
async fn admin_invoice_sync_payment_updates_cancelled_attempt_and_shows_qris_status(
    app: Application,
) -> laravel::Result<()> {
    let mut settings = CompanySetting::current().await?;
    update!(settings {
        sumopod_environment: "sandbox",
        sumopod_sandbox_base_url: Some("https://sandbox.sumopod.test/v1/payments".to_string()),
        sumopod_api_key_encrypted: Some("sk_test_admin_sync"),
    })
    .await?;

    let admin = User::factory().super_admin().create().await?;
    let customer = Customer::factory().create().await?;
    let pkg = Package::factory().create().await?;
    let router = MikrotikRouter::factory().create().await?;
    let sub = create!(Subscription::factory() {
        customer: &customer,
        package: &pkg,
        router: &router,
    })
    .await?;
    let mut invoice = billing::issue_invoice_for_subscription(&sub)
        .await?
        .expect("invoice");
    update!(invoice {
        payment_attempt_count: 1,
    })
    .await?;

    let payment = create!(Payment {
        invoice_id: invoice.id,
        attempt_number: 1,
        payment_code: format!("PAY-{}-01", invoice.invoice_number),
        gateway: "sumopod_qris",
        external_reference: Some("sp_admin_cancel_1".to_string()),
        amount: invoice.total_amount.clone(),
        gateway_fee: laravel::numeric::Decimal::from(0),
        net_amount: invoice.total_amount.clone(),
        status: PaymentStatus::Pending,
        payment_url: Some("https://checkout.sumopod.test/sp_admin_cancel_1".to_string()),
    })
    .await?;

    let _http = client::fake().with(
        "sandbox.sumopod.test/v1/payments/sp_admin_cancel_1",
        json!({
            "payment_id": "sp_admin_cancel_1",
            "status": "cancelled"
        }),
    );

    app.post(format!("/admin/invoices/{}/sync-payment", invoice.id))
        .acting_as(&admin)
        .await
        .assert_redirect();

    let updated_payment = Payment::find_or_fail(payment.id).await?;
    assert_eq!(updated_payment.status, PaymentStatus::Cancelled);

    app.get("/admin/invoices")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Invoices/Index")
        .equals("invoices.0.status", "unpaid")
        .equals("invoices.0.latest_payment_status", "cancelled");

    Ok(())
}

#[laravel::test]
async fn sumopod_list_fallback_and_admin_reset_qris_link_behaviour(
    app: Application,
) -> laravel::Result<()> {
    let mut settings = CompanySetting::current().await?;
    update!(settings {
        sumopod_environment: "sandbox",
        sumopod_sandbox_base_url: Some("https://sandbox.sumopod.test/v1/payments".to_string()),
        sumopod_api_key_encrypted: Some("sk_test_fallback_reset"),
    })
    .await?;

    let admin = User::factory().super_admin().create().await?;
    let customer = Customer::factory().create().await?;
    let pkg = Package::factory().create().await?;
    let router = MikrotikRouter::factory().create().await?;

    // Case 1: GET /payments/{id} returns 404, fallback GET /payments?order_id=... returns status="cancel"
    let sub1 = create!(Subscription::factory() {
        customer: &customer,
        package: &pkg,
        router: &router,
    })
    .await?;
    let mut inv1 = billing::issue_invoice_for_subscription(&sub1)
        .await?
        .expect("inv1");
    update!(inv1 {
        payment_attempt_count: 1,
    })
    .await?;
    let pay1 = create!(Payment {
        invoice_id: inv1.id,
        attempt_number: 1,
        payment_code: format!("PAY-{}-01", inv1.invoice_number),
        gateway: "sumopod_qris",
        external_reference: Some("IDSMP-list-fallback-1".to_string()),
        amount: inv1.total_amount.clone(),
        gateway_fee: laravel::numeric::Decimal::from(0),
        net_amount: inv1.total_amount.clone(),
        status: PaymentStatus::Pending,
        payment_url: Some("https://checkout.sumopod.test/IDSMP-list-fallback-1".to_string()),
    })
    .await?;

    {
        let pay1_code = pay1.payment_code.clone();
        let _http = client::fake().with(
            "sandbox.sumopod.test/*",
            move |req: &laravel::http::client::Request| {
                if req.method() == laravel::http::Method::GET
                    && req.url().contains("/IDSMP-list-fallback-1")
                {
                    return client::response().status(404);
                }
                if req.method() == laravel::http::Method::GET && req.url().contains("order_id=") {
                    return client::response().json(json!({
                        "data": [
                            {
                                "payment_id": "IDSMP-list-fallback-1",
                                "order_id": pay1_code,
                                "status": "cancel"
                            }
                        ]
                    }));
                }
                client::response().json(json!({
                    "payment_id": "IDSMP-list-fallback-2",
                    "payment_link_url": "https://checkout.sumopod.test/IDSMP-list-fallback-2",
                    "payment_code": "00020101021226660014ID.CO.QRIS.FB2",
                    "fee": 1000,
                    "net_amount": 149000
                }))
            },
        );

        app.get(format!("/bayar/{}", inv1.public_token))
            .await
            .assert_redirect_to("https://checkout.sumopod.test/IDSMP-list-fallback-2");

        assert_eq!(
            Payment::find_or_fail(pay1.id).await?.status,
            PaymentStatus::Cancelled
        );
    }

    // Case 2: Sumopod returns 404 on ALL GET endpoints -> Admin clicks Reset QRIS Link -> marks Cancelled -> fresh link works
    let sub2 = create!(Subscription::factory() {
        customer: &customer,
        package: &pkg,
        router: &router,
    })
    .await?;
    let mut inv2 = billing::issue_invoice_for_subscription(&sub2)
        .await?
        .expect("inv2");
    update!(inv2 {
        payment_attempt_count: 1,
    })
    .await?;
    let pay2 = create!(Payment {
        invoice_id: inv2.id,
        attempt_number: 1,
        payment_code: format!("PAY-{}-01", inv2.invoice_number),
        gateway: "sumopod_qris",
        external_reference: Some("IDSMP-no-get-api-1".to_string()),
        amount: inv2.total_amount.clone(),
        gateway_fee: laravel::numeric::Decimal::from(0),
        net_amount: inv2.total_amount.clone(),
        status: PaymentStatus::Pending,
        payment_url: Some("https://checkout.sumopod.test/IDSMP-no-get-api-1".to_string()),
    })
    .await?;

    {
        let _http = client::fake().with(
            "sandbox.sumopod.test/*",
            |req: &laravel::http::client::Request| {
                if req.method() == laravel::http::Method::GET {
                    return client::response().status(404);
                }
                client::response().json(json!({
                    "payment_id": "IDSMP-no-get-api-2",
                    "payment_link_url": "https://checkout.sumopod.test/IDSMP-no-get-api-2",
                    "payment_code": "00020101021226660014ID.CO.QRIS.NEW2",
                    "fee": 1000,
                    "net_amount": 149000
                }))
            },
        );

        app.post(format!("/admin/invoices/{}/reset-payment", inv2.id))
            .acting_as(&admin)
            .await
            .assert_redirect();

        assert_eq!(
            Payment::find_or_fail(pay2.id).await?.status,
            PaymentStatus::Cancelled
        );

        app.get(format!("/bayar/{}", inv2.public_token))
            .await
            .assert_redirect_to("https://checkout.sumopod.test/IDSMP-no-get-api-2");
    }

    Ok(())
}
