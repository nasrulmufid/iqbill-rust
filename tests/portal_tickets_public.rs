use app::actions::billing;
use app::models::{
    Customer, Invoice, InvoiceStatus, MikrotikRouter, Package, Payment, PaymentStatus,
    Subscription, Ticket, TicketReply, User,
};
use laravel::hash;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;

#[laravel::test]
async fn portal_invoices_pdf_print_status_and_cross_tenant_isolation(
    app: Application,
) -> laravel::Result<()> {
    let owner_user = User::factory().customer().create().await?;
    let other_user = User::factory().customer().create().await?;

    let owner_customer = create!(Customer::factory() {
        user_id: Some(owner_user.id),
        full_name: "Budi Santoso",
    })
    .await?;
    let _other_customer = create!(Customer::factory() {
        user_id: Some(other_user.id),
        full_name: "Other Customer",
    })
    .await?;

    let pkg = Package::factory().create().await?;
    let router = MikrotikRouter::factory().create().await?;
    let sub = create!(Subscription::factory() {
        customer: &owner_customer,
        package: &pkg,
        router: &router,
    })
    .await?;

    let invoice = billing::issue_invoice_for_subscription(&sub)
        .await?
        .expect("invoice created");

    // Owner can view index, show, print, status, and download real PDF
    app.get("/portal/invoices")
        .acting_as(&owner_user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Portal/Invoices/Index");

    app.get(format!("/portal/invoices/{}", invoice.id))
        .acting_as(&owner_user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Portal/Invoices/Show");

    app.get(format!("/portal/invoices/{}/print", invoice.id))
        .acting_as(&owner_user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Portal/Invoices/Print");

    app.get(format!("/portal/invoices/{}/status", invoice.id))
        .acting_as(&owner_user)
        .await
        .assert_ok()
        .assert_json_path("invoice_status", "unpaid");

    let pdf_res = app
        .get(format!("/portal/invoices/{}/download", invoice.id))
        .acting_as(&owner_user)
        .await;
    pdf_res.assert_ok();
    assert!(pdf_res.text().starts_with("%PDF-1.4"));

    // Cross-tenant user must get 403 on all invoice endpoints
    app.get(format!("/portal/invoices/{}", invoice.id))
        .acting_as(&other_user)
        .await
        .assert_forbidden();
    app.get(format!("/portal/invoices/{}/download", invoice.id))
        .acting_as(&other_user)
        .await
        .assert_forbidden();
    app.get(format!("/portal/invoices/{}/status", invoice.id))
        .acting_as(&other_user)
        .await
        .assert_forbidden();
    app.post(format!("/portal/invoices/{}/session", invoice.id))
        .acting_as(&other_user)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn portal_account_can_update_email_and_password(app: Application) -> laravel::Result<()> {
    let user = User::factory().customer().create().await?;
    let customer = create!(Customer::factory() {
        user_id: Some(user.id),
    })
    .await?;

    app.get("/portal/account")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Portal/Account");

    app.put("/portal/account/profile")
        .acting_as(&user)
        .json(json!({ "email": "newcontact@iqbill.test" }))
        .await
        .assert_redirect();

    let updated_user = User::find_or_fail(user.id).await?;
    let updated_cust = Customer::find_or_fail(customer.id).await?;
    assert_eq!(updated_user.email.as_deref(), Some("newcontact@iqbill.test"));
    assert_eq!(updated_cust.email.as_deref(), Some("newcontact@iqbill.test"));

    // Reject wrong current password
    app.put("/portal/account/password")
        .acting_as(&updated_user)
        .json(json!({
            "current_password": "wrong-password",
            "password": "newpassword123",
            "password_confirmation": "newpassword123"
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["current_password"]);

    // Accept valid password change
    app.put("/portal/account/password")
        .acting_as(&updated_user)
        .json(json!({
            "current_password": "password",
            "password": "newpassword123",
            "password_confirmation": "newpassword123"
        }))
        .await
        .assert_redirect();

    let reloaded = User::find_or_fail(user.id).await?;
    assert!(hash::check("newpassword123", &reloaded.password).await);

    Ok(())
}

#[laravel::test]
async fn support_tickets_lifecycle_and_internal_note_privacy(
    app: Application,
) -> laravel::Result<()> {
    let customer_user = User::factory().customer().create().await?;
    let other_user = User::factory().customer().create().await?;
    let tech = User::factory().noc().create().await?;

    let customer = create!(Customer::factory() {
        user_id: Some(customer_user.id),
    })
    .await?;
    let sub = create!(Subscription::factory() {
        customer: &customer,
    })
    .await?;

    // Customer creates ticket
    app.post("/portal/tickets")
        .acting_as(&customer_user)
        .json(json!({
            "subscription_id": sub.id,
            "category": "gangguan",
            "priority": "high",
            "subject": "LOS merah di modem",
            "description": "Indikator LOS berkedip merah sejak jam 08:00."
        }))
        .await
        .assert_redirect();

    let ticket = Ticket::query()
        .filter(Ticket::customer_id.eq(customer.id))
        .first()
        .await?
        .expect("ticket created");
    assert_eq!(ticket.status, "open");

    // Cross-tenant customer cannot view or reply
    app.get(format!("/portal/tickets/{}", ticket.id))
        .acting_as(&other_user)
        .await
        .assert_forbidden();

    // Technician claims ticket (adds internal note and transitions to in_progress)
    app.post(format!("/admin/tickets/{}/claim", ticket.id))
        .acting_as(&tech)
        .await
        .assert_redirect();

    let claimed = Ticket::find_or_fail(ticket.id).await?;
    assert_eq!(claimed.assigned_to_user_id, Some(tech.id));
    assert_eq!(claimed.status, "in_progress");

    // Technician sends internal note + public reply
    app.post(format!("/admin/tickets/{}/reply", ticket.id))
        .acting_as(&tech)
        .json(json!({
            "message": "Internal: cek ODP tiang 4",
            "is_internal_note": true
        }))
        .await
        .assert_redirect();

    app.post(format!("/admin/tickets/{}/reply", ticket.id))
        .acting_as(&tech)
        .json(json!({
            "message": "Teknisi sedang menuju lokasi Anda.",
            "is_internal_note": false
        }))
        .await
        .assert_redirect();

    // Update status to resolved
    app.patch(format!("/admin/tickets/{}/status", ticket.id))
        .acting_as(&tech)
        .json(json!({
            "status": "resolved",
            "resolution_notes": "Patchcord diganti, sinyal normal -18 dBm."
        }))
        .await
        .assert_redirect();

    let resolved = Ticket::find_or_fail(ticket.id).await?;
    assert_eq!(resolved.status, "resolved");
    assert!(resolved.resolved_at.is_some());

    // Customer sees only public replies (internal notes are filtered out)
    let all_replies = TicketReply::query()
        .filter(TicketReply::ticket_id.eq(ticket.id))
        .count()
        .await?;
    assert_eq!(all_replies, 3); // claim internal + internal + public

    app.get(format!("/portal/tickets/{}", ticket.id))
        .acting_as(&customer_user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Portal/Tickets/Show")
        .has_count("replies", 1)
        .equals("replies.0.message", "Teknisi sedang menuju lokasi Anda.");

    Ok(())
}

#[laravel::test]
async fn public_smart_payment_redirect_handles_missing_paid_active_and_fallback(
    app: Application,
) -> laravel::Result<()> {
    // Missing token -> 404
    app.get("/bayar/non-existent-token")
        .await
        .assert_not_found();

    let customer = create!(Customer::factory() {
        full_name: "Budi Santoso",
    })
    .await?;
    assert_eq!(customer.masked_name(), "B*** S****");

    let sub = create!(Subscription::factory() {
        customer: &customer,
    })
    .await?;

    // Unpaid invoice without payment session -> PaymentFallback
    let unpaid_inv = create!(Invoice::factory() {
        customer: &customer,
        subscription: &sub,
        public_token: "tok_fallback_001",
        status: InvoiceStatus::Unpaid,
    })
    .await?;

    app.get("/bayar/tok_fallback_001")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Public/PaymentFallback")
        .equals("masked_name", "B*** S****");

    // Add active pending payment with payment_url -> 302 redirect to gateway
    let expires = laravel::now().timestamp().checked_add(30.minutes()).unwrap();
    create!(Payment::factory() {
        invoice: &unpaid_inv,
        status: PaymentStatus::Pending,
        payment_url: Some("https://pay.sumopod.example/checkout/abc".to_string()),
        qris_expires_at: Some(expires),
    })
    .await?;

    app.get("/bayar/tok_fallback_001")
        .await
        .assert_redirect_to("https://pay.sumopod.example/checkout/abc");

    // Paid invoice -> PaymentPaid page
    let _paid_inv = create!(Invoice::factory() {
        customer: &customer,
        subscription: &sub,
        billing_period_start: laravel::time::civil::Date::constant(2026, 11, 1),
        billing_period_end: laravel::time::civil::Date::constant(2026, 11, 30),
        public_token: "tok_paid_002",
        status: InvoiceStatus::Paid,
        paid_at: Some(laravel::now()),
    })
    .await?;

    app.get("/bayar/tok_paid_002")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Public/PaymentPaid")
        .equals("masked_name", "B*** S****");

    // Cancelled invoice -> 404
    let _cancelled = create!(Invoice::factory() {
        customer: &customer,
        subscription: &sub,
        billing_period_start: laravel::time::civil::Date::constant(2026, 10, 1),
        billing_period_end: laravel::time::civil::Date::constant(2026, 10, 31),
        public_token: "tok_cancelled_003",
        status: InvoiceStatus::Cancelled,
    })
    .await?;

    app.get("/bayar/tok_cancelled_003")
        .await
        .assert_not_found();

    Ok(())
}
