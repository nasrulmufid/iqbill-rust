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
