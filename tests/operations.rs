use app::actions::spreadsheets;
use app::models::{
    Customer, Invoice, InvoiceStatus, MikrotikRouter, Package, Payment, PaymentStatus,
    Subscription, SubscriptionStatus, User,
};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn noc_can_manage_packages_and_routers_while_finance_is_forbidden(
    app: Application,
) -> laravel::Result<()> {
    let noc = User::factory().noc().create().await?;
    let finance = User::factory().finance().create().await?;

    app.get("/admin/packages")
        .acting_as(&finance)
        .await
        .assert_forbidden();
    app.get("/admin/routers")
        .acting_as(&finance)
        .await
        .assert_forbidden();

    app.post("/admin/routers")
        .acting_as(&noc)
        .json(json!({
            "name": "NAS-CORE-01",
            "ros_version_type": "v7",
            "host": "10.10.10.1",
            "api_port": 8728,
            "rest_port": 443,
            "ssh_port": 22,
            "use_ssl": true,
            "username": "apiuser",
            "password": "super-secret-router-pass",
            "isolir_address_list": "ISOLIR",
            "isolir_profile_name": "ISOLIR",
            "is_active": true
        }))
        .await
        .assert_redirect_to("/admin/routers");

    let router = MikrotikRouter::query()
        .filter(MikrotikRouter::name.eq("NAS-CORE-01"))
        .first()
        .await?
        .expect("router created");
    assert_eq!(router.password_encrypted.as_str(), "super-secret-router-pass");

    app.put(format!("/admin/routers/{}", router.id))
        .acting_as(&noc)
        .json(json!({
            "name": "NAS-CORE-01-EDITED",
            "ros_version_type": "v7",
            "host": "10.10.10.1",
            "api_port": 8728,
            "rest_port": 443,
            "ssh_port": 22,
            "use_ssl": true,
            "username": "apiuser",
            "password": "",
            "isolir_address_list": "ISOLIR",
            "isolir_profile_name": "ISOLIR",
            "is_active": true
        }))
        .await
        .assert_redirect_to("/admin/routers");

    let edited_router = MikrotikRouter::find_or_fail(router.id).await?;
    assert_eq!(edited_router.name, "NAS-CORE-01-EDITED");
    assert_eq!(
        edited_router.password_encrypted.as_str(),
        "super-secret-router-pass"
    );

    app.post("/admin/packages")
        .acting_as(&noc)
        .json(json!({
            "code": "HOME-50M",
            "name": "Home 50 Mbps Burst",
            "mikrotik_profile_name": "prof-50m",
            "speed_download_mbps": 50,
            "speed_upload_mbps": 25,
            "burst_enabled": true,
            "burst_limit_download": "75M",
            "burst_limit_upload": "35M",
            "burst_threshold_download": "40M",
            "burst_threshold_upload": "20M",
            "burst_time_download": 10,
            "burst_time_upload": 10,
            "priority": 4,
            "price": "300000",
            "tax_rate": "11",
            "is_active": true,
            "router_ids": [router.id]
        }))
        .await
        .assert_redirect_to("/admin/packages");

    let pkg = Package::query()
        .filter(Package::code.eq("HOME-50M"))
        .first()
        .await?
        .expect("package created");
    assert_eq!(pkg.mikrotik_rate_limit(), "25M/50M 35M/75M 20M/40M 10/10 4");

    // Another router not assigned to HOME-50M must be rejected when creating a subscription
    let other_router = MikrotikRouter::factory().create().await?;
    let customer = Customer::factory().create().await?;

    app.post("/admin/subscriptions")
        .acting_as(&noc)
        .json(json!({
            "customer_id": customer.id,
            "package_id": pkg.id,
            "mikrotik_router_id": other_router.id,
            "service_username": "blocked_pppoe",
            "service_password": "secret",
            "billing_day": 5,
            "next_billing_date": "2026-12-15",
            "status": "active"
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["mikrotik_router_id"]);

    Ok(())
}

#[laravel::test]
async fn customer_onboarding_cash_and_online_plus_quick_search_and_portal_account(
    app: Application,
) -> laravel::Result<()> {
    let admin = User::factory().super_admin().create().await?;
    let router = MikrotikRouter::factory().create().await?;
    let package = Package::factory().create().await?;

    // 1. Register customer with CASH payment -> immediately active & paid invoice
    app.post("/admin/customers")
        .acting_as(&admin)
        .json(json!({
            "full_name": "Andi Wijaya",
            "phone_whatsapp": "0812-3456-7890",
            "email": "andi@example.com",
            "installation_address": "Jl. Mawar No. 5",
            "package_id": package.id,
            "mikrotik_router_id": router.id,
            "service_username": "andi.pppoe",
            "payment_method": "cash",
            "auto_isolate": true
        }))
        .await
        .assert_redirect();

    let customer = Customer::query()
        .filter(Customer::full_name.eq("Andi Wijaya"))
        .first()
        .await?
        .expect("customer created");
    assert_eq!(customer.phone_whatsapp, "6281234567890");
    assert!(customer.user_id.is_some());

    let sub = Subscription::query()
        .filter(Subscription::customer_id.eq(customer.id))
        .first()
        .await?
        .expect("subscription created");
    assert_eq!(sub.status, SubscriptionStatus::Active);

    let inv = Invoice::query()
        .filter(Invoice::customer_id.eq(customer.id))
        .first()
        .await?
        .expect("invoice issued");
    assert_eq!(inv.status, InvoiceStatus::Paid);

    let pay = Payment::query()
        .filter(Payment::invoice_id.eq(inv.id))
        .first()
        .await?
        .expect("payment recorded");
    assert_eq!(pay.status, PaymentStatus::Paid);
    assert_eq!(pay.gateway, "manual_cash");

    // 2. Quick search finds customer by PPPoE username
    app.get("/admin/customers/quick-search?q=andi.pppoe")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_json_path("results.0.full_name", "Andi Wijaya");

    // 3. Update portal account username
    app.post(format!("/admin/customers/{}/portal-account", customer.id))
        .acting_as(&admin)
        .json(json!({
            "username": "andi_portal",
            "email": "andi@example.com",
            "password": "newpassword123",
            "is_active": true
        }))
        .await
        .assert_redirect();

    let linked_user = User::find_or_fail(customer.user_id.unwrap()).await?;
    assert_eq!(linked_user.username.as_deref(), Some("andi_portal"));

    // 4. Customer detail page renders
    app.get(format!("/admin/customers/{}", customer.id))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Customers/Show")
        .has("subscriptions")
        .has("invoices");

    Ok(())
}

#[laravel::test]
async fn customer_spreadsheet_export_template_import_and_formula_neutralization(
    app: Application,
) -> laravel::Result<()> {
    let admin = User::factory().super_admin().create().await?;
    let _existing = create!(Customer::factory() {
        customer_code: "CUST-EXP-1",
        full_name: "=SUM(A1:A2)",
    })
    .await?;

    assert_eq!(
        spreadsheets::neutralize_spreadsheet_cell("=SUM(A1:A2)"),
        "'=SUM(A1:A2)"
    );
    assert_eq!(
        spreadsheets::neutralize_spreadsheet_cell("Normal Name"),
        "Normal Name"
    );

    let export_res = app.get("/admin/customers/export").acting_as(&admin).await;
    export_res.assert_ok();
    assert!(export_res.text().starts_with("PK"));

    let tpl_res = app
        .get("/admin/customers/import-template")
        .acting_as(&admin)
        .await;
    tpl_res
        .assert_ok()
        .assert_download("customer-import-template.xlsx");
    assert!(tpl_res.text().starts_with("PK"));

    let csv_data = b"customer_code,full_name,phone_whatsapp,email,installation_address\nCUST-IMP-01,Siti Rahma,081399988877,siti@example.com,Jl. Melati 9\n";
    let result = spreadsheets::import_customers("csv", csv_data).await?;
    assert_eq!(result.imported, 1);
    assert!(result.errors.is_empty());

    let imported = Customer::query()
        .filter(Customer::customer_code.eq("CUST-IMP-01"))
        .first()
        .await?
        .expect("imported customer exists");
    assert_eq!(imported.phone_whatsapp, "6281399988877");

    Ok(())
}
