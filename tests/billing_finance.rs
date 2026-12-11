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
