use app::jobs::SendWhatsAppNotificationJob;
use app::models::{
    Customer, Invoice, InvoiceStatus, MikrotikRouter, Package, Subscription, SubscriptionStatus, Ticket, User,
};
use laravel::model::create;
use laravel::queue;
use laravel::testing::prelude::*;

#[laravel::test]
async fn guests_receive_unauthorized_on_mobile_api_v1(app: Application) {
    app.get("/api/v1/auth/me")
        .header("accept", "application/json")
        .await
        .assert_unauthorized();

    app.get("/api/v1/admin/dashboard")
        .header("accept", "application/json")
        .await
        .assert_unauthorized();
}

#[laravel::test]
async fn staff_can_login_use_bearer_token_and_logout(app: Application) -> laravel::Result<()> {
    let staff = create!(User::factory().super_admin() {
        name: "Nasrul Admin",
        email: Some("mobile-admin@iqbill.test".to_string()),
        password: "secret-password",
    })
    .await?;

    let login = app
        .post("/api/v1/auth/login")
        .json(json!({
            "identifier": "mobile-admin@iqbill.test",
            "password": "secret-password",
            "device_name": "Pixel 9 Pro"
        }))
        .await;

    login
        .assert_created()
        .assert_json_path("token_type", "Bearer")
        .assert_json_path("user.id", staff.id)
        .assert_json_path("user.can_manage_finance", true)
        .assert_json_path("user.can_manage_noc", true);

    let body: serde_json::Value = login.json();
    let token = body["token"].as_str().expect("bearer token").to_string();
    assert!(token.starts_with("iqb_"));

    app.get("/api/v1/auth/me")
        .header("accept", "application/json")
        .header("authorization", format!("Bearer {token}"))
        .await
        .assert_ok()
        .assert_json_path("user.email", "mobile-admin@iqbill.test");

    app.post("/api/v1/auth/logout")
        .header("accept", "application/json")
        .header("authorization", format!("Bearer {token}"))
        .await
        .assert_ok();

    app.get("/api/v1/auth/me")
        .header("accept", "application/json")
        .header("authorization", format!("Bearer {token}"))
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn customer_and_invalid_credentials_are_rejected_on_mobile_v1_login(app: Application) -> laravel::Result<()> {
    create!(User::factory().customer() {
        email: Some("cust@iqbill.test".to_string()),
        password: "password",
    })
    .await?;

    app.post("/api/v1/auth/login")
        .json(json!({
            "identifier": "cust@iqbill.test",
            "password": "password",
        }))
        .await
        .assert_forbidden();

    app.post("/api/v1/auth/login")
        .json(json!({
            "identifier": "cust@iqbill.test",
            "password": "wrong-password",
        }))
        .await
        .assert_status(422);

    Ok(())
}

#[laravel::test]
async fn staff_can_fetch_dashboard_and_manage_customers_with_rbac(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let noc = User::factory().noc().create().await?;
    let finance = User::factory().finance().create().await?;
    let router = MikrotikRouter::factory().create().await?;
    let pkg = Package::factory().create().await?;

    let login = app
        .post("/api/v1/auth/login")
        .json(json!({
            "identifier": noc.email.as_deref().unwrap(),
            "password": "password",
        }))
        .await;
    login.assert_created();
    let noc_token = login.json()["token"].as_str().unwrap().to_string();

    let fin_login = app
        .post("/api/v1/auth/login")
        .json(json!({
            "identifier": finance.email.as_deref().unwrap(),
            "password": "password",
        }))
        .await;
    fin_login.assert_created();
    let fin_token = fin_login.json()["token"].as_str().unwrap().to_string();

    app.get("/api/v1/admin/dashboard")
        .header("accept", "application/json")
        .header("authorization", format!("Bearer {noc_token}"))
        .await
        .assert_ok()
        .assert_json_path("metrics.active_routers", 1)
        .assert_json_path("permissions.can_manage_noc", true)
        .assert_json_path("permissions.can_manage_finance", false);

    // Finance cannot onboard a new customer (NOC/SuperAdmin only)
    app.post("/api/v1/admin/customers")
        .header("authorization", format!("Bearer {fin_token}"))
        .json(json!({
            "full_name": "Blocked Customer",
            "phone_whatsapp": "081234567890",
            "installation_address": "Jl. Mawar 1",
        }))
        .await
        .assert_forbidden();

    // NOC can onboard customer with GPS coordinates
    let created = app
        .post("/api/v1/admin/customers")
        .header("authorization", format!("Bearer {noc_token}"))
        .json(json!({
            "full_name": "Hendra Wijaya",
            "phone_whatsapp": "081288990011",
            "installation_address": "Jl. Melati No. 14",
            "latitude": "-6.915422",
            "longitude": "107.612904",
            "package_id": pkg.id,
            "mikrotik_router_id": router.id,
            "payment_method": "cash"
        }))
        .await;
    created
        .assert_created()
        .assert_json_path("customer.full_name", "Hendra Wijaya");

    let customer_id = created.json()["customer"]["id"].as_i64().unwrap();

    app.get("/api/v1/admin/customers?search=Hendra")
        .header("accept", "application/json")
        .header("authorization", format!("Bearer {noc_token}"))
        .await
        .assert_ok()
        .assert_json_path("customers.0.full_name", "Hendra Wijaya");

    app.get(format!("/api/v1/admin/customers/{customer_id}"))
        .header("accept", "application/json")
        .header("authorization", format!("Bearer {noc_token}"))
        .await
        .assert_ok()
        .assert_json_path("customer.id", customer_id)
        .assert_json_path("customer.latitude", "-6.915422");

    drop(queue);
    Ok(())
}

#[laravel::test]
async fn finance_can_receive_cash_via_mobile_api_and_noc_cannot(app: Application) -> laravel::Result<()> {
    let _queue = queue::fake();
    let finance = User::factory().finance().create().await?;
    let noc = User::factory().noc().create().await?;
    let customer = Customer::factory().create().await?;
    let pkg = Package::factory().create().await?;
    let router = MikrotikRouter::factory().create().await?;
    let sub = create!(Subscription::factory() {
        customer_id: customer.id,
        package_id: pkg.id,
        mikrotik_router_id: router.id,
        status: SubscriptionStatus::Isolated,
    })
    .await?;
    let invoice = create!(Invoice::factory() {
        customer_id: customer.id,
        subscription_id: sub.id,
        status: InvoiceStatus::Overdue,
    })
    .await?;

    let fin_token = app
        .post("/api/v1/auth/login")
        .json(json!({ "identifier": finance.email.as_deref().unwrap(), "password": "password" }))
        .await
        .json()["token"]
        .as_str()
        .unwrap()
        .to_string();

    let noc_token = app
        .post("/api/v1/auth/login")
        .json(json!({ "identifier": noc.email.as_deref().unwrap(), "password": "password" }))
        .await
        .json()["token"]
        .as_str()
        .unwrap()
        .to_string();

    app.post(format!("/api/v1/admin/invoices/{}/manual-payment", invoice.id))
        .header("accept", "application/json")
        .header("authorization", format!("Bearer {noc_token}"))
        .await
        .assert_forbidden();

    app.post(format!("/api/v1/admin/invoices/{}/manual-payment", invoice.id))
        .header("accept", "application/json")
        .header("authorization", format!("Bearer {fin_token}"))
        .await
        .assert_ok()
        .assert_json_path("invoice.status", "paid")
        .assert_json_path("subscription.status", "active");

    app.get("/api/v1/admin/invoices?status=paid")
        .header("accept", "application/json")
        .header("authorization", format!("Bearer {fin_token}"))
        .await
        .assert_ok()
        .assert_json_path("invoices.0.id", invoice.id);

    Ok(())
}

#[laravel::test]
async fn staff_can_claim_reply_and_resolve_tickets_via_mobile_api(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let _noc = create!(User::factory().noc() {
        name: "Raka NOC",
        email: Some("raka@iqbill.test".to_string()),
        password: "password",
    })
    .await?;
    let customer = Customer::factory().create().await?;
    let ticket = create!(Ticket::factory() {
        customer_id: customer.id,
        subject: "LOS merah modem",
        status: "open",
        priority: "high",
    })
    .await?;

    let token = app
        .post("/api/v1/auth/login")
        .json(json!({ "identifier": "raka@iqbill.test", "password": "password" }))
        .await
        .json()["token"]
        .as_str()
        .unwrap()
        .to_string();

    app.get("/api/v1/admin/tickets")
        .header("accept", "application/json")
        .header("authorization", format!("Bearer {token}"))
        .await
        .assert_ok()
        .assert_json_path("tickets.0.id", ticket.id);

    app.post(format!("/api/v1/admin/tickets/{}/claim", ticket.id))
        .header("accept", "application/json")
        .header("authorization", format!("Bearer {token}"))
        .await
        .assert_ok()
        .assert_json_path("ticket.assigned_to_name", "Raka NOC")
        .assert_json_path("ticket.status", "in_progress");

    app.post(format!("/api/v1/admin/tickets/{}/reply", ticket.id))
        .header("authorization", format!("Bearer {token}"))
        .json(json!({
            "message": "Bawa patchcord SC/APC cadangan",
            "is_internal_note": true
        }))
        .await
        .assert_created()
        .assert_json_path("reply.is_internal_note", true);

    app.patch(format!("/api/v1/admin/tickets/{}/status", ticket.id))
        .header("authorization", format!("Bearer {token}"))
        .json(json!({
            "status": "resolved",
            "resolution_notes": "Patchcord diganti, redaman -18 dBm normal."
        }))
        .await
        .assert_ok()
        .assert_json_path("ticket.status", "resolved");

    app.get(format!("/api/v1/admin/tickets/{}", ticket.id))
        .header("accept", "application/json")
        .header("authorization", format!("Bearer {token}"))
        .await
        .assert_ok()
        .assert_json_path("ticket.status", "resolved");

    queue.assert_pushed_where::<SendWhatsAppNotificationJob>(|job| {
        job.customer_id == customer.id && job.template_key == "ticket_updated"
    });

    Ok(())
}
