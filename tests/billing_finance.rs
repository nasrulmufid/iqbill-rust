use app::actions::billing;
use app::models::{
    AuditLog, Customer, Invoice, InvoiceStatus, MikrotikRouter, Package, Payment, PaymentStatus,
    Subscription, SubscriptionStatus, User,
};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::civil::Date;

#[laravel::test]
async fn manual_active_period_restores_isolated_subscription_when_date_is_future(
    app: Application,
) -> laravel::Result<()> {
    let noc = User::factory().noc().create().await?;
    let sub = create!(Subscription::factory() {
        status: SubscriptionStatus::Isolated,
        next_billing_date: Date::constant(2026, 12, 1),
        isolated_at: Some(laravel::now()),
    })
    .await?;

    let future_date = billing::add_days(billing::today_jakarta(), 15);

    app.patch(format!("/admin/subscriptions/{}/active-period", sub.id))
        .acting_as(&noc)
        .json(json!({
            "next_billing_date": future_date.to_string(),
            "reason": "Customer requested grace extension"
        }))
        .await
        .assert_redirect();

    let updated = Subscription::find_or_fail(sub.id).await?;
    assert_eq!(updated.next_billing_date, future_date);
    assert_eq!(updated.status, SubscriptionStatus::Active);
    assert!(updated.isolated_at.is_none());
    assert_eq!(updated.mikrotik_pending_action.as_deref(), Some("restore"));

    let audit_exists = AuditLog::query()
        .filter(
            AuditLog::auditable_id.eq(sub.id)
                & AuditLog::action.eq(billing::AUDIT_ACTIVE_PERIOD),
        )
        .exists()
        .await?;
    assert!(audit_exists);

    Ok(())
}

#[laravel::test]
async fn bulk_active_period_adjusts_only_active_subscriptions(
    app: Application,
) -> laravel::Result<()> {
    let admin = User::factory().super_admin().create().await?;
    let active_sub = create!(Subscription::factory() {
        status: SubscriptionStatus::Active,
        next_billing_date: Date::constant(2026, 12, 20),
    })
    .await?;
    let isolated_sub = create!(Subscription::factory() {
        status: SubscriptionStatus::Isolated,
        next_billing_date: Date::constant(2026, 12, 5),
    })
    .await?;

    app.post("/admin/customers/bulk-active-period")
        .acting_as(&admin)
        .json(json!({
            "target_scope": "all_active",
            "delta_days": 5,
            "reason": "Gangguan fiber massal"
        }))
        .await
        .assert_redirect_to("/admin/customers");

    let active_after = Subscription::find_or_fail(active_sub.id).await?;
    let isolated_after = Subscription::find_or_fail(isolated_sub.id).await?;

    assert_eq!(active_after.next_billing_date, Date::constant(2026, 12, 25));
    assert_eq!(isolated_after.next_billing_date, Date::constant(2026, 12, 5));

    Ok(())
}

#[laravel::test]
async fn finance_can_record_manual_invoice_payment_and_export_finance_xlsx(
    app: Application,
) -> laravel::Result<()> {
    let finance = User::factory().finance().create().await?;
    let noc = User::factory().noc().create().await?;

    let customer = Customer::factory().create().await?;
    let package = Package::factory().create().await?;
    let router = MikrotikRouter::factory().create().await?;
    let sub = create!(Subscription::factory() {
        customer: &customer,
        package: &package,
        router: &router,
        status: SubscriptionStatus::Isolated,
        next_billing_date: Date::constant(2026, 12, 1),
    })
    .await?;

    let invoice = billing::issue_invoice_for_subscription(&sub)
        .await?
        .expect("invoice issued");

    // NOC cannot record manual cash payments or view finance report
    app.post(format!("/admin/invoices/{}/manual-payment", invoice.id))
        .acting_as(&noc)
        .await
        .assert_forbidden();
    app.get("/admin/finance")
        .acting_as(&noc)
        .await
        .assert_forbidden();

    // Finance can record manual payment
    app.post(format!("/admin/invoices/{}/manual-payment", invoice.id))
        .acting_as(&finance)
        .await
        .assert_redirect();

    let paid_invoice = Invoice::find_or_fail(invoice.id).await?;
    assert_eq!(paid_invoice.status, InvoiceStatus::Paid);
    assert!(paid_invoice.paid_at.is_some());

    let restored_sub = Subscription::find_or_fail(sub.id).await?;
    assert_eq!(restored_sub.status, SubscriptionStatus::Active);
    assert!(restored_sub.next_billing_date > Date::constant(2026, 12, 1));

    let payment = Payment::query()
        .filter(Payment::invoice_id.eq(invoice.id) & Payment::status.eq(PaymentStatus::Paid))
        .first()
        .await?
        .expect("cash payment recorded");
    assert_eq!(payment.recorded_by_user_id, Some(finance.id));

    // Finance page & XLSX export work
    app.get("/admin/finance")
        .acting_as(&finance)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Finance/Index")
        .has("totals")
        .has("payments");

    let xlsx = app.get("/admin/finance/export").acting_as(&finance).await;
    xlsx.assert_ok();
    assert!(xlsx.text().starts_with("PK"));

    Ok(())
}

#[laravel::test]
async fn receive_cash_and_manual_payment_send_whatsapp_and_telegram_notifications(
    app: Application,
) -> laravel::Result<()> {
    app.seed(app::seeders::notification_templates).await;

    let mut settings = app::models::CompanySetting::current().await?;
    laravel::model::update!(settings {
        wa_gateway_url: Some("http://gowa-cash.test:3000".to_string()),
        wa_device_id: Some("iqbill".to_string()),
        wa_basic_auth_user: Some("admin".to_string()),
        wa_basic_auth_password_encrypted: Some("secret_gowa"),
        telegram_enabled: true,
        telegram_notify_payment: true,
        telegram_bot_token_encrypted: Some("998877:CASHTEST"),
        telegram_chat_id: Some("-100555666".to_string()),
    })
    .await?;

    let finance = User::factory().finance().create().await?;
    let customer = create!(Customer::factory() {
        full_name: "Budi Cash",
        phone_whatsapp: "6281234567890",
    })
    .await?;
    let package = create!(Package::factory() {
        name: "Home Fiber 20 Mbps",
    })
    .await?;
    let router = MikrotikRouter::factory().create().await?;

    let sub1 = create!(Subscription::factory() {
        customer: &customer,
        package: &package,
        router: &router,
        status: SubscriptionStatus::Active,
        next_billing_date: Date::constant(2026, 12, 10),
    })
    .await?;

    let http = laravel::http::client::fake()
        .with(
            "gowa-cash.test:3000/send/message",
            json!({ "code": "SUCCESS", "message": "Message sent" }),
        )
        .with(
            "api.telegram.org/*",
            json!({ "ok": true, "result": { "message_id": 101 } }),
        );

    // 1. Admin Receive Cash on subscription
    app.post(format!("/admin/subscriptions/{}/receive-cash", sub1.id))
        .acting_as(&finance)
        .await
        .assert_redirect();

    http.assert_sent(|req| {
        req.url().contains("gowa-cash.test:3000/send/message")
            && req.data()["phone"]
                .as_str()
                .is_some_and(|p| p.contains("6281234567890"))
            && req.data()["message"]
                .as_str()
                .is_some_and(|m| m.contains("Budi Cash") && m.contains("Home Fiber 20 Mbps"))
    });
    http.assert_sent(|req| {
        req.url().contains("api.telegram.org/")
            && req.data()["text"]
                .as_str()
                .is_some_and(|t| t.contains("Manual Cash") && t.contains("Budi Cash"))
    });
    http.assert_sent_count(2);

    let wa_logs = app::models::WhatsappNotificationLog::query()
        .filter(app::models::WhatsappNotificationLog::template_type.eq("payment_receipt"))
        .get()
        .await?;
    assert_eq!(wa_logs.len(), 1);
    assert_eq!(wa_logs[0].delivery_status, "sent");

    // 2. Admin Mark Paid (Cash) on specific invoice
    let sub2 = create!(Subscription::factory() {
        customer: &customer,
        package: &package,
        router: &router,
        status: SubscriptionStatus::Isolated,
        next_billing_date: Date::constant(2026, 12, 1),
    })
    .await?;
    let inv2 = billing::issue_invoice_for_subscription(&sub2)
        .await?
        .expect("invoice 2");

    app.post(format!("/admin/invoices/{}/manual-payment", inv2.id))
        .acting_as(&finance)
        .await
        .assert_redirect();

    http.assert_sent_count(4);
    assert_eq!(
        app::models::WhatsappNotificationLog::query()
            .filter(app::models::WhatsappNotificationLog::template_type.eq("payment_receipt"))
            .count()
            .await?,
        2
    );

    Ok(())
}

#[laravel::test]
async fn super_admin_can_void_manual_cash_payment_and_rejects_online_qris_void(
    app: Application,
) -> laravel::Result<()> {
    let admin = User::factory().super_admin().create().await?;
    let finance = User::factory().finance().create().await?;
    let customer = Customer::factory().create().await?;
    let package = Package::factory().create().await?;
    let router = MikrotikRouter::factory().create().await?;

    // 1. Isolated subscription receives mistaken cash payment
    let initial_date = Date::constant(2026, 12, 1);
    let sub = create!(Subscription::factory() {
        customer: &customer,
        package: &package,
        router: &router,
        status: SubscriptionStatus::Isolated,
        next_billing_date: initial_date,
        isolated_at: Some(laravel::now()),
    })
    .await?;

    app.post(format!("/admin/subscriptions/{}/receive-cash", sub.id))
        .acting_as(&finance)
        .await
        .assert_redirect();

    let paid_inv = Invoice::query()
        .filter(Invoice::subscription_id.eq(sub.id))
        .first()
        .await?
        .expect("cash invoice");
    assert_eq!(paid_inv.status, InvoiceStatus::Paid);

    let sub_after_cash = Subscription::find_or_fail(sub.id).await?;
    assert_eq!(sub_after_cash.status, SubscriptionStatus::Active);
    assert!(sub_after_cash.next_billing_date > initial_date);

    // Finance cannot void cash payment (SuperAdmin only)
    app.post(format!("/admin/invoices/{}/void-cash-payment", paid_inv.id))
        .acting_as(&finance)
        .json(json!({ "reason": "Salah pilih customer" }))
        .await
        .assert_forbidden();

    // SuperAdmin voids cash payment -> rolls back payment, invoice, and subscription
    app.post(format!("/admin/invoices/{}/void-cash-payment", paid_inv.id))
        .acting_as(&admin)
        .json(json!({ "reason": "Salah pilih customer, harusnya Customer A" }))
        .await
        .assert_redirect();

    let voided_inv = Invoice::find_or_fail(paid_inv.id).await?;
    assert!(matches!(
        voided_inv.status,
        InvoiceStatus::Unpaid | InvoiceStatus::Overdue
    ));
    assert!(voided_inv.paid_at.is_none());

    let voided_pay = Payment::query()
        .filter(Payment::invoice_id.eq(paid_inv.id))
        .first()
        .await?
        .expect("payment");
    assert_eq!(voided_pay.status, PaymentStatus::Cancelled);
    assert!(voided_pay.paid_at.is_none());

    let reverted_sub = Subscription::find_or_fail(sub.id).await?;
    assert_eq!(reverted_sub.next_billing_date, initial_date);
    assert_eq!(reverted_sub.status, SubscriptionStatus::Isolated);
    assert_eq!(reverted_sub.mikrotik_pending_action.as_deref(), Some("isolate"));

    let void_audit = AuditLog::query()
        .filter(
            AuditLog::action.eq(billing::AUDIT_VOID_MANUAL_CASH)
                & AuditLog::auditable_id.eq(paid_inv.id),
        )
        .exists()
        .await?;
    assert!(void_audit);

    // 2. Paid invoice via Sumopod QRIS CANNOT be voided
    let sub_online = create!(Subscription::factory() {
        customer: &customer,
        package: &package,
        router: &router,
        status: SubscriptionStatus::Active,
        next_billing_date: Date::constant(2026, 12, 20),
    })
    .await?;
    let mut inv_online = billing::issue_invoice_for_subscription(&sub_online)
        .await?
        .expect("online invoice");
    let now = laravel::now().timestamp();
    laravel::model::update!(inv_online {
        status: InvoiceStatus::Paid,
        paid_at: Some(now),
    })
    .await?;
    let qris_pay = create!(Payment {
        invoice_id: inv_online.id,
        attempt_number: 1,
        payment_code: format!("PAY-{}-01", inv_online.invoice_number),
        gateway: "sumopod_qris",
        external_reference: Some("sp_paid_no_void_1".to_string()),
        amount: inv_online.total_amount.clone(),
        gateway_fee: laravel::numeric::Decimal::from(0),
        net_amount: inv_online.total_amount.clone(),
        status: PaymentStatus::Paid,
        paid_at: Some(now),
        settled_at: Some(now),
    })
    .await?;

    app.post(format!("/admin/invoices/{}/void-cash-payment", inv_online.id))
        .acting_as(&admin)
        .json(json!({ "reason": "Try voiding online QRIS" }))
        .await
        .assert_status(422);

    assert_eq!(
        Invoice::find_or_fail(inv_online.id).await?.status,
        InvoiceStatus::Paid
    );
    assert_eq!(
        Payment::find_or_fail(qris_pay.id).await?.status,
        PaymentStatus::Paid
    );

    Ok(())
}

#[laravel::test]
async fn invoice_due_date_matches_active_period_new_customer_is_one_day_and_overdue_stays_payable(
    app: Application,
) -> laravel::Result<()> {
    use app::models::CompanySetting;
    use laravel::http::client;
    use laravel::model::update;
    use laravel::time::ToSpan;

    let _queue = laravel::queue::fake();

    let admin = User::factory().super_admin().create().await?;
    let pkg = Package::factory().create().await?;
    let router = MikrotikRouter::factory().create().await?;
    let today = billing::today_jakarta();

    let mut settings = CompanySetting::current().await?;
    update!(settings {
        sumopod_environment: "sandbox",
        sumopod_sandbox_base_url: Some("https://sandbox.sumopod.test/v1/payments".to_string()),
        sumopod_api_key_encrypted: Some("sp_test_key"),
        sumopod_webhook_verification_mode: "token",
        sumopod_webhook_token_encrypted: Some("tok_overdue_test"),
    })
    .await?;

    // 1. Existing/recurring subscription: due_date ALWAYS equals active period (next_billing_date),
    //    even if isolir_day is set to a different day (e.g. 25)
    let existing_cust = Customer::factory().create().await?;
    let active_until = Date::constant(2026, 12, 19);
    let sub_existing = create!(Subscription::factory() {
        customer: &existing_cust,
        package: &pkg,
        router: &router,
        status: SubscriptionStatus::Active,
        billing_day: 19,
        isolir_day: Some(25),
        next_billing_date: active_until,
    })
    .await?;
    let inv_existing = billing::issue_invoice_for_subscription(&sub_existing)
        .await?
        .expect("recurring invoice");
    assert_eq!(inv_existing.due_date, active_until);

    // 2. New customer onboarding (Online & Cash): initial invoice due_date is exactly 1 day (today + 1)
    let expected_new_due = billing::add_days(today, 1);

    app.post("/admin/customers")
        .acting_as(&admin)
        .json(json!({
            "full_name": "Pelanggan Baru Online",
            "phone_whatsapp": "081234500001",
            "installation_address": "Jl. Baru Online No. 1",
            "package_id": pkg.id,
            "mikrotik_router_id": router.id,
            "service_username": "baru.online",
            "isolir_day": 28,
            "payment_method": "online",
            "auto_isolate": true
        }))
        .await
        .assert_redirect();

    let sub_new_online = Subscription::query()
        .filter(Subscription::service_username.eq("baru.online"))
        .first()
        .await?
        .expect("new online sub");
    let inv_new_online = Invoice::query()
        .filter(Invoice::subscription_id.eq(sub_new_online.id))
        .first()
        .await?
        .expect("new online invoice");
    assert_eq!(inv_new_online.due_date, expected_new_due);
    assert_eq!(inv_new_online.status, InvoiceStatus::Unpaid);

    app.post("/admin/customers")
        .acting_as(&admin)
        .json(json!({
            "full_name": "Pelanggan Baru Cash",
            "phone_whatsapp": "081234500002",
            "installation_address": "Jl. Baru Cash No. 2",
            "package_id": pkg.id,
            "mikrotik_router_id": router.id,
            "service_username": "baru.cash",
            "payment_method": "cash",
            "auto_isolate": true
        }))
        .await
        .assert_redirect();

    let sub_new_cash = Subscription::query()
        .filter(Subscription::service_username.eq("baru.cash"))
        .first()
        .await?
        .expect("new cash sub");
    let inv_new_cash = Invoice::query()
        .filter(Invoice::subscription_id.eq(sub_new_cash.id))
        .first()
        .await?
        .expect("new cash invoice");
    assert_eq!(inv_new_cash.due_date, expected_new_due);
    assert_eq!(inv_new_cash.status, InvoiceStatus::Paid);

    // 3. Overdue invoice (with Isolated subscription & previously expired QRIS attempt) stays fully payable:
    //    - Smart Pay Link /bayar/{token} expires stale attempt & creates fresh checkout URL
    //    - Portal /portal/invoices/{id} & POST /portal/invoices/{id}/session (Renew QR) succeed
    //    - Webhook settlement marks Paid & auto-restores Isolated subscription to Active
    let portal_user = User::factory().customer().create().await?;
    let overdue_cust = create!(Customer::factory() {
        user_id: Some(portal_user.id),
    })
    .await?;
    let overdue_sub = create!(Subscription::factory() {
        customer_id: overdue_cust.id,
        package_id: pkg.id,
        mikrotik_router_id: router.id,
        status: SubscriptionStatus::Isolated,
        next_billing_date: billing::add_days(today, -3),
    })
    .await?;
    let mut overdue_inv = billing::issue_invoice_for_subscription(&overdue_sub)
        .await?
        .expect("overdue invoice");
    update!(overdue_inv {
        status: InvoiceStatus::Overdue,
    })
    .await?;

    let past_expiry = laravel::now()
        .timestamp()
        .checked_sub(2.hours())
        .unwrap_or_else(|_| laravel::now().timestamp());
    let stale_payment = create!(Payment {
        invoice_id: overdue_inv.id,
        attempt_number: 1,
        payment_code: format!("PAY-{}-01", overdue_inv.invoice_number),
        external_reference: Some("sp_stale_overdue_01".to_string()),
        gateway: "sumopod_qris",
        amount: overdue_inv.total_amount.clone(),
        gateway_fee: laravel::numeric::Decimal::from(0),
        net_amount: overdue_inv.total_amount.clone(),
        payment_url: Some("https://checkout.sumopod.test/sp_stale_01".to_string()),
        qris_expires_at: Some(past_expiry),
        status: PaymentStatus::Pending,
    })
    .await?;
    update!(overdue_inv {
        payment_attempt_count: 1,
    })
    .await?;

    // 3a. Smart Pay Link creates fresh Attempt #2 & expires stale Attempt #1
    {
        let _http = client::fake().with(
            "sandbox.sumopod.test/*",
            |req: &laravel::http::client::Request| {
                if req.method() == laravel::http::Method::GET {
                    return client::response().status(404);
                }
                client::response().json(json!({
                    "payment_id": "sp_overdue_fresh_02",
                    "payment_link_url": "https://checkout.sumopod.test/sp_overdue_fresh_02",
                    "payment_code": "00020101021226660014ID.CO.QRIS.OVERDUE02",
                    "fee": 0
                }))
            },
        );

        app.get(format!("/bayar/{}", overdue_inv.public_token))
            .await
            .assert_redirect_to("https://checkout.sumopod.test/sp_overdue_fresh_02");
    }

    assert_eq!(
        Payment::find_or_fail(stale_payment.id).await?.status,
        PaymentStatus::Expired
    );

    // 3b. Portal invoice detail & Renew QR (force_new: true) work on Overdue invoice
    {
        let _http = client::fake().with(
            "sandbox.sumopod.test/*",
            |req: &laravel::http::client::Request| {
                if req.method() == laravel::http::Method::GET {
                    return client::response().status(404);
                }
                client::response().json(json!({
                    "payment_id": "sp_overdue_renew_03",
                    "payment_link_url": "https://checkout.sumopod.test/sp_overdue_renew_03",
                    "payment_code": "00020101021226660014ID.CO.QRIS.OVERDUE03",
                    "fee": 0
                }))
            },
        );

        app.get(format!("/portal/invoices/{}", overdue_inv.id))
            .acting_as(&portal_user)
            .await
            .assert_ok()
            .assert_inertia()
            .component("Portal/Invoices/Show")
            .equals("invoice.status", "overdue");

        let renewed: serde_json::Value = app
            .post(format!("/portal/invoices/{}/session", overdue_inv.id))
            .acting_as(&portal_user)
            .json(json!({ "force_new": true }))
            .await
            .assert_ok()
            .json();
        assert_eq!(
            renewed["payment_url"],
            "https://checkout.sumopod.test/sp_overdue_renew_03"
        );
    }

    // 3c. Webhook payment.succeeded settles the Overdue invoice & restores Isolated subscription to Active
    let latest_pay = Payment::query()
        .filter(Payment::external_reference.eq("sp_overdue_renew_03"))
        .first()
        .await?
        .expect("renewed payment");

    app.post("/api/webhooks/sumopod")
        .header("x-webhook-token", "tok_overdue_test")
        .json(json!({
            "event_type": "payment.succeeded",
            "data": {
                "payment_id": "sp_overdue_renew_03",
                "order_id": latest_pay.payment_code,
                "amount": overdue_inv.total_amount.to_string().parse::<f64>().unwrap_or(0.0),
                "currency": "IDR",
                "status": "succeeded"
            }
        }))
        .await
        .assert_ok();

    assert_eq!(
        Invoice::find_or_fail(overdue_inv.id).await?.status,
        InvoiceStatus::Paid
    );
    let restored_overdue_sub = Subscription::find_or_fail(overdue_sub.id).await?;
    assert_eq!(restored_overdue_sub.status, SubscriptionStatus::Active);
    assert_eq!(
        restored_overdue_sub.next_billing_date,
        billing::add_month_no_overflow(today)
    );

    // 4. Verify prepaid Option 1 cycle calculation:
    //    - Overdue 20 Dec 2026 (Isolated) paid on 10 Feb 2027 -> active until 10 Mar 2027, billing/isolir day = 10
    //    - Overdue 20 Dec 2026 (Isolated) paid on 25 Dec 2026 -> active until 25 Jan 2027, billing/isolir day = 25
    //    - Active 20 Dec 2026 paid early on 15 Dec 2026 -> active until 20 Jan 2027, billing/isolir day stays 20
    let mut sub_case = create!(Subscription::factory() {
        customer: &existing_cust,
        package: &pkg,
        router: &router,
        status: SubscriptionStatus::Isolated,
        billing_day: 20,
        isolir_day: Some(20),
        next_billing_date: Date::constant(2026, 12, 20),
    })
    .await?;
    let inv_dec20 = billing::issue_invoice_for_subscription(&sub_case)
        .await?
        .expect("dec 20 invoice");
    assert_eq!(inv_dec20.due_date, Date::constant(2026, 12, 20));
    assert_eq!(inv_dec20.billing_period_end, Date::constant(2027, 1, 19));

    let paid_feb10 =
        billing::resolve_payment_cycle(&sub_case, &inv_dec20, Date::constant(2027, 2, 10));
    assert_eq!(paid_feb10.next_billing_date, Date::constant(2027, 3, 10));
    assert_eq!(paid_feb10.billing_day, 10);
    assert_eq!(paid_feb10.isolir_day, Some(10));
    assert!(paid_feb10.cycle_reset_from_payment);

    let paid_dec25 =
        billing::resolve_payment_cycle(&sub_case, &inv_dec20, Date::constant(2026, 12, 25));
    assert_eq!(paid_dec25.next_billing_date, Date::constant(2027, 1, 25));
    assert_eq!(paid_dec25.billing_day, 25);
    assert_eq!(paid_dec25.isolir_day, Some(25));
    assert!(paid_dec25.cycle_reset_from_payment);

    update!(sub_case {
        status: SubscriptionStatus::Active,
    })
    .await?;
    let paid_early_dec15 =
        billing::resolve_payment_cycle(&sub_case, &inv_dec20, Date::constant(2026, 12, 15));
    assert_eq!(
        paid_early_dec15.next_billing_date,
        Date::constant(2027, 1, 20)
    );
    assert_eq!(paid_early_dec15.billing_day, 20);
    assert_eq!(paid_early_dec15.isolir_day, Some(20));
    assert!(!paid_early_dec15.cycle_reset_from_payment);

    Ok(())
}

