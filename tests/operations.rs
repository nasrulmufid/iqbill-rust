use app::actions::spreadsheets;
use app::models::{
    Customer, Invoice, InvoiceStatus, MikrotikRouter, Package, Payment, PaymentStatus, Subscription,
    SubscriptionStatus, User,
};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn noc_can_manage_packages_and_routers_while_finance_is_forbidden(app: Application) -> laravel::Result<()> {
    let noc = User::factory().noc().create().await?;
    let finance = User::factory().finance().create().await?;

    app.get("/admin/packages").acting_as(&finance).await.assert_forbidden();
    app.get("/admin/routers").acting_as(&finance).await.assert_forbidden();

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
    assert_eq!(edited_router.password_encrypted.as_str(), "super-secret-router-pass");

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

    assert_eq!(spreadsheets::neutralize_spreadsheet_cell("=SUM(A1:A2)"), "'=SUM(A1:A2)");
    assert_eq!(spreadsheets::neutralize_spreadsheet_cell("Normal Name"), "Normal Name");

    let export_res = app.get("/admin/customers/export").acting_as(&admin).await;
    export_res.assert_ok();
    assert!(export_res.text().starts_with("PK"));

    let tpl_res = app.get("/admin/customers/import-template").acting_as(&admin).await;
    tpl_res.assert_ok().assert_download("customer-import-template.xlsx");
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

#[test]
fn parse_expired_date_supports_common_migration_formats_and_excel_serials() {
    use laravel::time::civil::Date;

    assert_eq!(
        spreadsheets::parse_expired_date("16-12-2026").unwrap(),
        Date::constant(2026, 12, 16)
    );
    assert_eq!(
        spreadsheets::parse_expired_date("16/12/2026").unwrap(),
        Date::constant(2026, 12, 16)
    );
    assert_eq!(
        spreadsheets::parse_expired_date("2026-12-16").unwrap(),
        Date::constant(2026, 12, 16)
    );
    assert_eq!(
        spreadsheets::parse_expired_date("2026/12/16").unwrap(),
        Date::constant(2026, 12, 16)
    );
    assert_eq!(
        spreadsheets::parse_expired_date("2026-12-16T00:00:00").unwrap(),
        Date::constant(2026, 12, 16)
    );
    assert_eq!(
        spreadsheets::parse_expired_date("46372").unwrap(),
        Date::constant(2026, 12, 16)
    );
    assert!(spreadsheets::parse_expired_date("not-a-date").is_err());
    assert!(spreadsheets::parse_expired_date("32-13-2026").is_err());
}

#[laravel::test]
async fn customer_migration_import_with_expired_day_handles_isolation_h7_and_reimport(
    _app: Application,
) -> laravel::Result<()> {
    use app::actions::billing;
    use app::console;
    use app::models::{Invoice, InvoiceStatus, Subscription, SubscriptionStatus};
    use rust_xlsxwriter::{ExcelDateTime, Format, Workbook};

    let pkg = create!(Package::factory() {
        code: "MIG-20M",
        name: "Migration 20M",
    })
    .await?;
    let router = create!(MikrotikRouter::factory() {
        name: "NAS-MIG-01",
    })
    .await?;

    let today = billing::today_jakarta();
    let expired_past = billing::add_days(today, -1);
    let within_h7 = billing::add_days(today, 3);
    let future_beyond_h7 = billing::add_days(today, 20);

    let csv_data = format!(
        "customer_code,full_name,phone_whatsapp,installation_address,package_code,router_name,service_username,service_password,expired_day,auto_isolate\n\
         MIG-001,Pelanggan Isolir,08111111111,Jl. Satu,{pkg_code},{router_name},pppoe.isolir,pass1,{d_past},1\n\
         MIG-002,Pelanggan H7,08122222222,Jl. Dua,{pkg_code},{router_name},pppoe.h7,pass2,{d_h7},1\n\
         MIG-003,Pelanggan Aman,08133333333,Jl. Tiga,{pkg_code},{router_name},pppoe.aman,pass3,{d_future},1\n\
         MIG-004,Pelanggan VIP,08144444444,Jl. Empat,{pkg_code},{router_name},pppoe.vip,pass4,{d_past},0\n",
        pkg_code = pkg.code,
        router_name = router.name,
        d_past = spreadsheets::format_date_dmy(expired_past),
        d_h7 = spreadsheets::format_date_dmy(within_h7),
        d_future = spreadsheets::format_date_dmy(future_beyond_h7),
    );

    let result = spreadsheets::import_customers("csv", csv_data.as_bytes()).await?;
    assert!(result.errors.is_empty(), "unexpected errors: {:?}", result.errors);
    assert_eq!(result.imported, 4);
    assert_eq!(result.isolated, 1);
    assert_eq!(result.invoices_created, 3);

    // 1. Expired + auto_isolate=1 -> Isolated + Overdue invoice with due_date = expired_past
    let sub_isolir = Subscription::query()
        .filter(Subscription::service_username.eq("pppoe.isolir"))
        .first()
        .await?
        .expect("sub_isolir");
    assert_eq!(sub_isolir.status, SubscriptionStatus::Isolated);
    assert!(sub_isolir.isolated_at.is_some());
    assert_eq!(sub_isolir.next_billing_date, expired_past);
    assert_eq!(sub_isolir.mikrotik_pending_action.as_deref(), Some("isolate"));

    let inv_isolir = Invoice::query()
        .filter(Invoice::subscription_id.eq(sub_isolir.id))
        .first()
        .await?
        .expect("inv_isolir");
    assert_eq!(inv_isolir.status, InvoiceStatus::Overdue);
    assert_eq!(inv_isolir.due_date, expired_past);

    // Paying the imported overdue invoice restores service for a full 1 month from payment date (prepaid)
    let (paid_inv, _payment) = billing::receive_cash(&sub_isolir, Some(&inv_isolir), None, None).await?;
    assert_eq!(paid_inv.status, InvoiceStatus::Paid);
    let restored_sub = Subscription::find_or_fail(sub_isolir.id).await?;
    assert_eq!(restored_sub.status, SubscriptionStatus::Active);
    assert_eq!(restored_sub.next_billing_date, billing::add_month_no_overflow(today));

    // 2. Within H-7 -> Active + Unpaid invoice with due_date = within_h7
    let sub_h7 = Subscription::query()
        .filter(Subscription::service_username.eq("pppoe.h7"))
        .first()
        .await?
        .expect("sub_h7");
    assert_eq!(sub_h7.status, SubscriptionStatus::Active);
    assert_eq!(sub_h7.next_billing_date, within_h7);
    let inv_h7 = Invoice::query()
        .filter(Invoice::subscription_id.eq(sub_h7.id))
        .first()
        .await?
        .expect("inv_h7");
    assert_eq!(inv_h7.status, InvoiceStatus::Unpaid);
    assert_eq!(inv_h7.due_date, within_h7);

    // 3. Future beyond H-7 -> Active + 0 invoices at import time (and generate_due_invoices skips it)
    let sub_future = Subscription::query()
        .filter(Subscription::service_username.eq("pppoe.aman"))
        .first()
        .await?
        .expect("sub_future");
    assert_eq!(sub_future.status, SubscriptionStatus::Active);
    assert_eq!(sub_future.next_billing_date, future_beyond_h7);
    assert_eq!(
        Invoice::query()
            .filter(Invoice::subscription_id.eq(sub_future.id))
            .count()
            .await?,
        0
    );
    assert_eq!(console::billing::generate_due_invoices().await?, 0);

    // 4. Expired + auto_isolate=0 -> stays Active, still gets Overdue invoice
    let sub_vip = Subscription::query()
        .filter(Subscription::service_username.eq("pppoe.vip"))
        .first()
        .await?
        .expect("sub_vip");
    assert_eq!(sub_vip.status, SubscriptionStatus::Active);
    assert_eq!(sub_vip.next_billing_date, expired_past);
    let inv_vip = Invoice::query()
        .filter(Invoice::subscription_id.eq(sub_vip.id))
        .first()
        .await?
        .expect("inv_vip");
    assert_eq!(inv_vip.status, InvoiceStatus::Overdue);

    // 5. Re-import updates existing subscription's expired_day and isolates if now past due
    let reimport_csv = format!(
        "customer_code,full_name,phone_whatsapp,installation_address,package_code,router_name,service_username,expired_day,auto_isolate\n\
         MIG-003,Pelanggan Aman,08133333333,Jl. Tiga,{pkg_code},{router_name},pppoe.aman,{d_past},1\n",
        pkg_code = pkg.code,
        router_name = router.name,
        d_past = spreadsheets::format_date_dmy(expired_past),
    );
    let reimport_res = spreadsheets::import_customers("csv", reimport_csv.as_bytes()).await?;
    assert!(reimport_res.errors.is_empty());
    assert_eq!(reimport_res.updated, 1);
    assert_eq!(reimport_res.isolated, 1);
    assert_eq!(reimport_res.invoices_created, 1);

    let sub_future_updated = Subscription::find_or_fail(sub_future.id).await?;
    assert_eq!(sub_future_updated.status, SubscriptionStatus::Isolated);
    assert_eq!(sub_future_updated.next_billing_date, expired_past);

    // 6. Native XLSX Excel date cell import works cleanly (day 30 also keeps exact due_date)
    let mut wb = Workbook::new();
    let ws = wb.add_worksheet();
    let headers = [
        "customer_code",
        "full_name",
        "phone_whatsapp",
        "installation_address",
        "package_code",
        "router_name",
        "service_username",
        "expired_day",
    ];
    for (c, h) in headers.iter().enumerate() {
        ws.write_string(0, c as u16, *h).unwrap();
    }
    ws.write_string(1, 0, "MIG-XLS-1").unwrap();
    ws.write_string(1, 1, "Excel Date User").unwrap();
    ws.write_string(1, 2, "08155555555").unwrap();
    ws.write_string(1, 3, "Jl. Excel 1").unwrap();
    ws.write_string(1, 4, &pkg.code).unwrap();
    ws.write_string(1, 5, &router.name).unwrap();
    ws.write_string(1, 6, "pppoe.xlsdate").unwrap();
    let date_fmt = Format::new().set_num_format("dd-mm-yyyy");
    let excel_dt = ExcelDateTime::from_ymd(
        expired_past.year() as u16,
        expired_past.month() as u8,
        expired_past.day() as u8,
    )
    .unwrap();
    ws.write_datetime_with_format(1, 7, &excel_dt, &date_fmt).unwrap();
    let xlsx_bytes = wb.save_to_buffer().unwrap();

    let xls_res = spreadsheets::import_customers("xlsx", &xlsx_bytes).await?;
    assert!(xls_res.errors.is_empty(), "xlsx errors: {:?}", xls_res.errors);
    assert_eq!(xls_res.imported, 1);
    assert_eq!(xls_res.isolated, 1);
    assert_eq!(xls_res.invoices_created, 1);

    let sub_xls = Subscription::query()
        .filter(Subscription::service_username.eq("pppoe.xlsdate"))
        .first()
        .await?
        .expect("sub_xls");
    assert_eq!(sub_xls.next_billing_date, expired_past);
    assert_eq!(sub_xls.status, SubscriptionStatus::Isolated);

    Ok(())
}

#[laravel::test]
async fn customer_import_reports_validation_failures_without_orphans_and_prevents_reimport_duplicates(
    _app: Application,
) -> laravel::Result<()> {
    use app::actions::billing;
    use app::models::{Subscription, SubscriptionStatus};

    let pkg = create!(Package::factory() {
        code: "VAL-20M",
        name: "Validation 20M",
    })
    .await?;
    let router = create!(MikrotikRouter::factory() {
        name: "NAS-VAL-01",
    })
    .await?;

    let today = billing::today_jakarta();
    let d_future = spreadsheets::format_date_dmy(billing::add_days(today, 20));
    let d_past = spreadsheets::format_date_dmy(billing::add_days(today, -1));

    // Row 2: valid (no customer_code, billing_day 31)
    // Row 3: valid (billing_day 29)
    // Row 4: valid (billing_day 30)
    // Row 5: invalid expired_day -> must NOT create orphan customer
    // Row 6: invalid package + invalid billing_day 99 -> must NOT create orphan customer
    // Row 7: duplicate service_username from Row 2 -> rejected
    // Row 8: invalid phone + missing router_name -> rejected
    let csv_data = format!(
        "customer_code,full_name,phone_whatsapp,installation_address,package_code,router_name,service_username,expired_day,billing_day\n\
         ,Valid User,08123456789,Jl. Valid,{pkg_code},{router_name},pppoe.valid,{d_future},31\n\
         ,Day 29 User,08123456788,Jl. Day29,{pkg_code},{router_name},pppoe.day29,{d_future},29\n\
         ,Day 30 User,08123456787,Jl. Day30,{pkg_code},{router_name},pppoe.day30,{d_future},30\n\
         BAD-01,Bad Date User,08123456780,Jl. Bad,{pkg_code},{router_name},pppoe.baddate,32-13-2026,10\n\
         BAD-02,Bad Pkg User,08123456781,Jl. Bad,NO-SUCH-PKG,{router_name},pppoe.badpkg,{d_future},99\n\
         BAD-03,Dup User,08123456782,Jl. Dup,{pkg_code},{router_name},pppoe.valid,{d_future},10\n\
         BAD-04,Bad Phone User,123,Jl. Short,{pkg_code},,pppoe.norouter,{d_future},10\n",
        pkg_code = pkg.code,
        router_name = router.name,
    );

    let res = spreadsheets::import_customers("csv", csv_data.as_bytes()).await?;
    assert_eq!(res.total_rows, 7);
    assert_eq!(res.imported, 3);
    assert_eq!(res.updated, 0);
    assert_eq!(res.failed, 4);
    assert_eq!(res.failures.len(), 4);

    assert_eq!(res.failures[0].row, 5);
    assert_eq!(res.failures[0].customer_code, "BAD-01");
    assert!(res.failures[0].reason.contains("expired_day"));

    assert_eq!(res.failures[1].row, 6);
    assert!(res.failures[1].reason.contains("NO-SUCH-PKG"));
    assert!(res.failures[1].reason.contains("billing_day"));

    assert_eq!(res.failures[2].row, 7);
    assert!(res.failures[2].reason.contains("duplicate service_username"));

    assert_eq!(res.failures[3].row, 8);
    assert!(res.failures[3].reason.contains("phone_whatsapp"));
    assert!(res.failures[3].reason.contains("router_name"));

    // Failed rows must NOT leave orphan Customer records behind
    assert_eq!(Customer::query().count().await?, 3);

    // Re-import the valid customer WITHOUT customer_code (matching via service_username) -> updates without duplicating
    let reimport_csv = format!(
        "customer_code,full_name,phone_whatsapp,installation_address,package_code,router_name,service_username,expired_day\n\
         ,Valid User Updated,08123456789,Jl. Valid Baru,{pkg_code},{router_name},pppoe.valid,{d_past}\n",
        pkg_code = pkg.code,
        router_name = router.name,
    );

    let reimport_res = spreadsheets::import_customers("csv", reimport_csv.as_bytes()).await?;
    assert_eq!(reimport_res.failed, 0);
    assert_eq!(reimport_res.imported, 0);
    assert_eq!(reimport_res.updated, 1);
    assert_eq!(reimport_res.isolated, 1);
    assert_eq!(reimport_res.invoices_created, 1);
    assert_eq!(Customer::query().count().await?, 3);

    let updated_sub = Subscription::query()
        .filter(Subscription::service_username.eq("pppoe.valid"))
        .first()
        .await?
        .expect("updated sub");
    assert_eq!(updated_sub.status, SubscriptionStatus::Isolated);

    Ok(())
}

#[laravel::test]
async fn pppoe_static_ip_validation_checks_availability_and_blocks_duplicates(app: Application) -> laravel::Result<()> {
    let _queue = laravel::queue::fake();

    let noc = User::factory().noc().create().await?;
    let finance = User::factory().finance().create().await?;
    let pkg = Package::factory().create().await?;
    let router = create!(MikrotikRouter::factory() {
        name: "NAS-PPPOE-01",
    })
    .await?;

    let customer_a = create!(Customer::factory() {
        customer_code: "IQ20260001",
        full_name: "Budi Santoso",
    })
    .await?;
    let customer_b = create!(Customer::factory() {
        customer_code: "IQ20260002",
        full_name: "Siti Aminah",
    })
    .await?;
    let customer_terminated = create!(Customer::factory() {
        customer_code: "IQ20260003",
        full_name: "Ex Customer",
    })
    .await?;

    let sub_a = create!(Subscription::factory() {
        customer_id: customer_a.id,
        package_id: pkg.id,
        mikrotik_router_id: router.id,
        service_username: "budi.pppoe",
        static_ip_address: Some("172.2.1.4".to_string()),
        status: SubscriptionStatus::Active,
    })
    .await?;

    let _sub_terminated = create!(Subscription::factory() {
        customer_id: customer_terminated.id,
        package_id: pkg.id,
        mikrotik_router_id: router.id,
        service_username: "ex.pppoe",
        static_ip_address: Some("172.2.1.99".to_string()),
        status: SubscriptionStatus::Terminated,
    })
    .await?;

    // 1. Finance role cannot access live check endpoint
    app.get("/admin/subscriptions/check-ip?ip=172.2.1.4")
        .acting_as(&finance)
        .await
        .assert_forbidden();

    // 2. Empty IP -> empty & available
    let empty_body: serde_json::Value = app
        .get("/admin/subscriptions/check-ip?ip=")
        .acting_as(&noc)
        .await
        .assert_ok()
        .json();
    assert_eq!(empty_body["status"], "empty");
    assert_eq!(empty_body["available"], true);

    // 3. Invalid IP format
    let invalid_body: serde_json::Value = app
        .get("/admin/subscriptions/check-ip?ip=999.2.1.4")
        .acting_as(&noc)
        .await
        .assert_ok()
        .json();
    assert_eq!(invalid_body["status"], "invalid");
    assert_eq!(invalid_body["valid"], false);
    assert_eq!(invalid_body["available"], false);

    // 4. Taken IP returns conflicting customer & router info
    let taken_body: serde_json::Value = app
        .get("/admin/subscriptions/check-ip?ip=172.2.1.4")
        .acting_as(&noc)
        .await
        .assert_ok()
        .json();
    assert_eq!(taken_body["status"], "taken");
    assert_eq!(taken_body["available"], false);
    assert_eq!(taken_body["conflict"]["customer_name"], "Budi Santoso");
    assert_eq!(taken_body["conflict"]["customer_code"], "IQ20260001");
    assert_eq!(taken_body["conflict"]["service_username"], "budi.pppoe");
    assert_eq!(taken_body["conflict"]["router_name"], "NAS-PPPOE-01");
    assert!(taken_body["message"].as_str().unwrap_or("").contains("Budi Santoso"));

    // 5. Same IP excluding own subscription is available
    let own_body: serde_json::Value = app
        .get(format!(
            "/admin/subscriptions/check-ip?ip=172.2.1.4&exclude_subscription_id={}",
            sub_a.id
        ))
        .acting_as(&noc)
        .await
        .assert_ok()
        .json();
    assert_eq!(own_body["status"], "available");
    assert_eq!(own_body["available"], true);

    // 6. Unused IP and Terminated subscription IP are both available
    let free_body: serde_json::Value = app
        .get("/admin/subscriptions/check-ip?ip=172.2.1.10")
        .acting_as(&noc)
        .await
        .assert_ok()
        .json();
    assert_eq!(free_body["status"], "available");
    assert_eq!(free_body["available"], true);

    let recycled_body: serde_json::Value = app
        .get("/admin/subscriptions/check-ip?ip=172.2.1.99")
        .acting_as(&noc)
        .await
        .assert_ok()
        .json();
    assert_eq!(recycled_body["status"], "available");
    assert_eq!(recycled_body["available"], true);

    // 7. POST /admin/customers rejects duplicate IP with informative message & creates no orphan
    let before_customers = Customer::query().count().await?;
    let cust_err: serde_json::Value = app
        .post("/admin/customers")
        .acting_as(&noc)
        .json(json!({
            "full_name": "Duplicate IP User",
            "phone_whatsapp": "6281234567890",
            "installation_address": "Jl. Mawar No. 1",
            "package_id": pkg.id,
            "mikrotik_router_id": router.id,
            "service_username": "dup.ip.user",
            "static_ip_address": "172.2.1.4",
            "payment_method": "cash",
            "auto_isolate": true
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["static_ip_address"])
        .json();
    let cust_err_msg = cust_err["errors"]["static_ip_address"][0].as_str().unwrap_or("");
    assert!(
        cust_err_msg.contains("Budi Santoso") && cust_err_msg.contains("budi.pppoe"),
        "expected conflict details in error message, got: {cust_err_msg}"
    );
    assert_eq!(Customer::query().count().await?, before_customers);

    // 8. POST /admin/subscriptions rejects duplicate & invalid IP, accepts recycled IP
    app.post("/admin/subscriptions")
        .acting_as(&noc)
        .json(json!({
            "customer_id": customer_b.id,
            "package_id": pkg.id,
            "mikrotik_router_id": router.id,
            "service_username": "siti.pppoe",
            "service_password": "secret",
            "static_ip_address": "172.2.1.4",
            "billing_day": 5,
            "next_billing_date": "2026-12-25",
            "status": "active"
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["static_ip_address"]);

    app.post("/admin/subscriptions")
        .acting_as(&noc)
        .json(json!({
            "customer_id": customer_b.id,
            "package_id": pkg.id,
            "mikrotik_router_id": router.id,
            "service_username": "siti.pppoe",
            "service_password": "secret",
            "static_ip_address": "not-an-ip",
            "billing_day": 5,
            "next_billing_date": "2026-12-25",
            "status": "active"
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["static_ip_address"]);

    app.post("/admin/subscriptions")
        .acting_as(&noc)
        .json(json!({
            "customer_id": customer_b.id,
            "package_id": pkg.id,
            "mikrotik_router_id": router.id,
            "service_username": "siti.pppoe",
            "service_password": "secret",
            "static_ip_address": "172.2.1.99",
            "billing_day": 5,
            "next_billing_date": "2026-12-25",
            "status": "active"
        }))
        .await
        .assert_redirect_to("/admin/subscriptions");

    let sub_b = Subscription::query()
        .filter(Subscription::service_username.eq("siti.pppoe"))
        .first()
        .await?
        .expect("sub_b created");

    // 9. PUT /admin/subscriptions/{id} blocks switching to another customer's IP, allows keeping own IP
    app.put(format!("/admin/subscriptions/{}", sub_b.id))
        .acting_as(&noc)
        .json(json!({
            "package_id": pkg.id,
            "mikrotik_router_id": router.id,
            "service_username": "siti.pppoe",
            "static_ip_address": "172.2.1.4",
            "billing_day": 5,
            "next_billing_date": "2026-12-25",
            "status": "active"
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["static_ip_address"]);

    app.put(format!("/admin/subscriptions/{}", sub_a.id))
        .acting_as(&noc)
        .json(json!({
            "package_id": pkg.id,
            "mikrotik_router_id": router.id,
            "service_username": "budi.pppoe",
            "static_ip_address": "172.2.1.4",
            "billing_day": 5,
            "next_billing_date": "2026-12-25",
            "status": "active"
        }))
        .await
        .assert_redirect_to("/admin/subscriptions");

    Ok(())
}

#[laravel::test]
async fn customer_detail_shows_pppoe_ip_and_mikrotik_ip_sync_pulls_manual_remote_address(
    app: Application,
) -> laravel::Result<()> {
    use app::services::mikrotik;
    use laravel::http::client;

    let noc = User::factory().noc().create().await?;
    let pkg = Package::factory().create().await?;
    let router = create!(MikrotikRouter::factory() {
        name: "NAS-IP-SYNC",
        ros_version_type: "v7",
        host: "10.88.0.1",
        rest_port: 443,
        use_ssl: true,
        is_active: true,
    })
    .await?;

    let cust_manual = create!(Customer::factory() {
        customer_code: "IQ20260101",
        full_name: "Manual IP User",
    })
    .await?;
    let cust_bulk = create!(Customer::factory() {
        customer_code: "IQ20260102",
        full_name: "Bulk Sync User",
    })
    .await?;
    let cust_conflict = create!(Customer::factory() {
        customer_code: "IQ20260103",
        full_name: "Conflict User",
    })
    .await?;
    let cust_auto = create!(Customer::factory() {
        customer_code: "IQ20260104",
        full_name: "Auto Usage Sync User",
    })
    .await?;

    let sub_manual = create!(Subscription::factory() {
        customer_id: cust_manual.id,
        package_id: pkg.id,
        mikrotik_router_id: router.id,
        service_username: "manual.user",
        static_ip_address: None::<String>,
        status: SubscriptionStatus::Active,
    })
    .await?;

    let sub_bulk = create!(Subscription::factory() {
        customer_id: cust_bulk.id,
        package_id: pkg.id,
        mikrotik_router_id: router.id,
        service_username: "bulk.user",
        static_ip_address: None::<String>,
        status: SubscriptionStatus::Active,
    })
    .await?;

    let sub_conflict = create!(Subscription::factory() {
        customer_id: cust_conflict.id,
        package_id: pkg.id,
        mikrotik_router_id: router.id,
        service_username: "conflict.user",
        static_ip_address: None::<String>,
        status: SubscriptionStatus::Active,
    })
    .await?;

    let sub_auto = create!(Subscription::factory() {
        customer_id: cust_auto.id,
        package_id: pkg.id,
        mikrotik_router_id: router.id,
        service_username: "auto.user",
        static_ip_address: None::<String>,
        status: SubscriptionStatus::Active,
    })
    .await?;

    // 1. Single subscription IP sync pulls remote-address from MikroTik /ppp/secret?name=...
    {
        let _http = client::fake().with(
            "*10.88.0.1*/rest/ppp/secret?name=manual.user",
            json!([{
                ".id": "*1",
                "name": "manual.user",
                "profile": "default",
                "remote-address": "172.2.1.40",
                "disabled": "false"
            }]),
        );

        app.post(format!("/admin/subscriptions/{}/sync-ip", sub_manual.id))
            .acting_as(&noc)
            .await
            .assert_redirect();
    }

    let reloaded_manual = Subscription::find_or_fail(sub_manual.id).await?;
    assert_eq!(reloaded_manual.static_ip_address.as_deref(), Some("172.2.1.40"));

    // 2. Router-wide Sync IP pulls bulk.user, skips conflict.user (duplicate of manual.user)
    {
        let _http = client::fake().with("*10.88.0.1*/rest/ppp/active", json!([])).with(
            "*10.88.0.1*/rest/ppp/secret",
            json!([
                {
                    ".id": "*1",
                    "name": "manual.user",
                    "profile": "default",
                    "remote-address": "172.2.1.40",
                    "disabled": "false"
                },
                {
                    ".id": "*2",
                    "name": "bulk.user",
                    "profile": "default",
                    "remote-address": "172.2.1.41",
                    "disabled": "false"
                },
                {
                    ".id": "*3",
                    "name": "conflict.user",
                    "profile": "default",
                    "remote-address": "172.2.1.40",
                    "disabled": "false"
                }
            ]),
        );

        app.post(format!("/admin/mikrotik/{}/sync-ips", router.id))
            .acting_as(&noc)
            .await
            .assert_redirect();
    }

    let reloaded_bulk = Subscription::find_or_fail(sub_bulk.id).await?;
    assert_eq!(reloaded_bulk.static_ip_address.as_deref(), Some("172.2.1.41"));

    let reloaded_conflict = Subscription::find_or_fail(sub_conflict.id).await?;
    assert_eq!(reloaded_conflict.static_ip_address, None);

    // 3. Scheduled sync_pppoe_usage auto-backfills empty static_ip_address & records connected IP
    {
        let _http = client::fake()
            .with("*10.88.0.1*/rest/interface", json!([]))
            .with(
                "*10.88.0.1*/rest/ppp/active",
                json!([{
                    ".id": "*A1",
                    "name": "auto.user",
                    "address": "172.2.1.42",
                    "uptime": "1h20m",
                    "caller-id": "AA:BB:CC:DD:EE:FF"
                }]),
            )
            .with(
                "*10.88.0.1*/rest/ppp/secret",
                json!([{
                    ".id": "*4",
                    "name": "auto.user",
                    "profile": "default",
                    "remote-address": "172.2.1.42",
                    "disabled": "false"
                }]),
            );

        let (synced, errors) = mikrotik::sync_pppoe_usage().await?;
        assert_eq!(synced, 1);
        assert_eq!(errors, 0);
    }

    let reloaded_auto = Subscription::find_or_fail(sub_auto.id).await?;
    assert_eq!(reloaded_auto.static_ip_address.as_deref(), Some("172.2.1.42"));

    // 4. Customer Detail page exposes both static_ip_address and last_connected_ip
    app.get(format!("/admin/customers/{}", cust_auto.id))
        .acting_as(&noc)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Customers/Show")
        .equals("subscriptions.0.static_ip_address", "172.2.1.42")
        .equals("subscriptions.0.last_connected_ip", "172.2.1.42");

    Ok(())
}

#[laravel::test]
async fn customer_detail_can_edit_pppoe_username_password_and_rename_mikrotik_secret(
    app: Application,
) -> laravel::Result<()> {
    use app::models::AuditLog;
    use laravel::http::client;

    let noc = User::factory().noc().create().await?;
    let finance = User::factory().finance().create().await?;
    let pkg = Package::factory().create().await?;
    let router = create!(MikrotikRouter::factory() {
        name: "NAS-PPPOE-EDIT",
        ros_version_type: "v7",
        host: "10.77.0.1",
        rest_port: 443,
        use_ssl: true,
        is_active: true,
    })
    .await?;

    let customer_a = Customer::factory().create().await?;
    let customer_b = Customer::factory().create().await?;

    let sub_a = create!(Subscription::factory() {
        customer_id: customer_a.id,
        package_id: pkg.id,
        mikrotik_router_id: router.id,
        service_username: "pppoe.old",
        service_password_encrypted: "oldpass123",
        static_ip_address: Some("172.2.2.10".to_string()),
        status: SubscriptionStatus::Active,
    })
    .await?;

    let _sub_b = create!(Subscription::factory() {
        customer_id: customer_b.id,
        package_id: pkg.id,
        mikrotik_router_id: router.id,
        service_username: "pppoe.taken",
        static_ip_address: Some("172.2.2.20".to_string()),
        status: SubscriptionStatus::Active,
    })
    .await?;

    // 1. Finance cannot edit PPPoE credentials
    app.patch(format!("/admin/subscriptions/{}/pppoe-credentials", sub_a.id))
        .acting_as(&finance)
        .json(json!({
            "service_username": "pppoe.blocked",
            "sync_to_mikrotik": false
        }))
        .await
        .assert_forbidden();

    // 2. Duplicate username & duplicate IP are rejected with 422
    app.patch(format!("/admin/subscriptions/{}/pppoe-credentials", sub_a.id))
        .acting_as(&noc)
        .json(json!({
            "service_username": "pppoe.taken",
            "static_ip_address": "172.2.2.10",
            "sync_to_mikrotik": false
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["service_username"]);

    app.patch(format!("/admin/subscriptions/{}/pppoe-credentials", sub_a.id))
        .acting_as(&noc)
        .json(json!({
            "service_username": "pppoe.old",
            "static_ip_address": "172.2.2.20",
            "sync_to_mikrotik": false
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["static_ip_address"]);

    // 3. Updating username + password + IP with sync_to_mikrotik renames old secret and updates MikroTik
    {
        let http = client::fake().with("*10.77.0.1*/rest/*", |req: &laravel::http::client::Request| {
            let url = req.url();
            if req.method() == laravel::http::Method::GET && url.contains("/ppp/profile") {
                return client::response().json(json!([{ ".id": "*P1", "name": "default" }]));
            }
            if req.method() == laravel::http::Method::GET && url.contains("/ppp/secret?name=pppoe.old") {
                return client::response().json(json!([{ ".id": "*S1", "name": "pppoe.old" }]));
            }
            if req.method() == laravel::http::Method::GET && url.contains("/ppp/secret?name=pppoe.new") {
                return client::response().json(json!([{ ".id": "*S1", "name": "pppoe.new" }]));
            }
            client::response().json(json!({ ".id": "*S1" }))
        });

        app.patch(format!("/admin/subscriptions/{}/pppoe-credentials", sub_a.id))
            .acting_as(&noc)
            .json(json!({
                "service_username": "pppoe.new",
                "service_password": "newsecret999",
                "static_ip_address": "172.2.2.15",
                "sync_to_mikrotik": true
            }))
            .await
            .assert_redirect();

        // Confirm rename PATCH happened on old secret ID with new name, and password was pushed
        http.assert_sent(|req| {
            req.method() == laravel::http::Method::PATCH
                && req.url().ends_with("/rest/ppp/secret/*S1")
                && String::from_utf8_lossy(req.body()).contains("\"name\":\"pppoe.new\"")
        });
        http.assert_sent(|req| {
            req.method() == laravel::http::Method::PATCH
                && req.url().ends_with("/rest/ppp/secret/*S1")
                && String::from_utf8_lossy(req.body()).contains("\"password\":\"newsecret999\"")
                && String::from_utf8_lossy(req.body()).contains("\"remote-address\":\"172.2.2.15\"")
        });
    }

    let updated = Subscription::find_or_fail(sub_a.id).await?;
    assert_eq!(updated.service_username, "pppoe.new");
    assert_eq!(updated.service_password_encrypted.as_str(), "newsecret999");
    assert_eq!(updated.static_ip_address.as_deref(), Some("172.2.2.15"));
    assert_eq!(updated.mikrotik_sync_status, "synced");

    // 4. Leaving password blank preserves existing password, and audit log does NOT leak plaintext password
    app.patch(format!("/admin/subscriptions/{}/pppoe-credentials", sub_a.id))
        .acting_as(&noc)
        .json(json!({
            "service_username": "pppoe.new2",
            "service_password": "",
            "static_ip_address": "172.2.2.15",
            "sync_to_mikrotik": false
        }))
        .await
        .assert_redirect();

    let updated2 = Subscription::find_or_fail(sub_a.id).await?;
    assert_eq!(updated2.service_username, "pppoe.new2");
    assert_eq!(updated2.service_password_encrypted.as_str(), "newsecret999");

    let audits = AuditLog::query()
        .filter(AuditLog::action.eq("subscription.pppoe_credentials_updated"))
        .get()
        .await?;
    assert_eq!(audits.len(), 2);
    for a in &audits {
        let serialized = serde_json::to_string(&a.new_values).unwrap_or_default();
        assert!(!serialized.contains("newsecret999"));
    }

    Ok(())
}

#[laravel::test]
async fn dashboard_paginated_tables_support_server_side_sorting_and_filtering(app: Application) -> laravel::Result<()> {
    use app::models::{PaymentWebhookLog, Ticket};
    use laravel::numeric::Decimal;
    use laravel::time::{Timestamp, civil::Date};

    let admin = User::factory().super_admin().create().await?;
    let portal_user = User::factory().create().await?;

    let router_a = create!(MikrotikRouter::factory() {
        name: "NAS-ALPHA",
    })
    .await?;
    let router_b = create!(MikrotikRouter::factory() {
        name: "NAS-BETA",
    })
    .await?;
    let pkg_basic = create!(Package::factory() {
        name: "Basic 10M",
        price: Decimal::from(100_000),
    })
    .await?;
    let pkg_pro = create!(Package::factory() {
        name: "Pro 50M",
        price: Decimal::from(350_000),
    })
    .await?;

    let cust_z = create!(Customer::factory() {
        full_name: "Zainal Abidin",
        customer_code: "IQ-SORT-Z",
        user_id: Some(portal_user.id),
    })
    .await?;
    let cust_a = create!(Customer::factory() {
        full_name: "Andi Pratama",
        customer_code: "IQ-SORT-A",
    })
    .await?;

    let sub_z = create!(Subscription::factory() {
        customer_id: cust_z.id,
        package_id: pkg_basic.id,
        mikrotik_router_id: router_a.id,
        service_username: "zainal.pppoe",
        static_ip_address: Some("172.16.9.10".to_string()),
        status: SubscriptionStatus::Active,
        next_billing_date: Date::constant(2026, 12, 25),
    })
    .await?;
    let sub_a = create!(Subscription::factory() {
        customer_id: cust_a.id,
        package_id: pkg_pro.id,
        mikrotik_router_id: router_b.id,
        service_username: "andi.pppoe",
        static_ip_address: Some("172.16.9.22".to_string()),
        status: SubscriptionStatus::Isolated,
        next_billing_date: Date::constant(2026, 12, 10),
    })
    .await?;

    // 1. Admin Customers: sort by name asc/desc, status filter, package filter, PPPoE IP search
    app.get("/admin/customers?sort=name&dir=asc")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Customers/Index")
        .equals("customers.0.full_name", "Andi Pratama")
        .equals("customers.1.full_name", "Zainal Abidin")
        .equals("sort", "name")
        .equals("dir", "asc");

    app.get("/admin/customers?sort=name&dir=desc")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Customers/Index")
        .equals("customers.0.full_name", "Zainal Abidin");

    app.get(format!(
        "/admin/customers?status=isolated&package_id={}&search=172.16.9.22",
        pkg_pro.id
    ))
    .acting_as(&admin)
    .await
    .assert_ok()
    .assert_inertia()
    .component("Admin/Customers/Index")
    .equals("pagination.total", 1)
    .equals("customers.0.customer_code", "IQ-SORT-A");

    // 2. Admin Subscriptions: sort by next_billing_date & filter by router_id
    app.get("/admin/subscriptions?sort=next_billing_date&dir=asc")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Subscriptions/Index")
        .equals("subscriptions.0.service_username", "andi.pppoe")
        .equals("subscriptions.1.service_username", "zainal.pppoe");

    app.get(format!("/admin/subscriptions?router_id={}", router_a.id))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Subscriptions/Index")
        .equals("pagination.total", 1)
        .equals("subscriptions.0.service_username", "zainal.pppoe");

    // 3. Invoices & Finance: sort by total_amount + filter by gateway/search
    let inv_small = create!(Invoice::factory() {
        customer_id: cust_z.id,
        subscription_id: sub_z.id,
        invoice_number: "INV-SORT-001",
        billing_period_start: Date::constant(2026, 11, 1),
        billing_period_end: Date::constant(2026, 11, 30),
        total_amount: Decimal::from(100_000),
        status: InvoiceStatus::Paid,
        due_date: Date::constant(2026, 12, 15),
    })
    .await?;
    let inv_big = create!(Invoice::factory() {
        customer_id: cust_z.id,
        subscription_id: sub_z.id,
        invoice_number: "INV-SORT-002",
        billing_period_start: Date::constant(2026, 12, 1),
        billing_period_end: Date::constant(2026, 12, 31),
        total_amount: Decimal::from(450_000),
        status: InvoiceStatus::Unpaid,
        due_date: Date::constant(2026, 12, 20),
    })
    .await?;
    let inv_other = create!(Invoice::factory() {
        customer_id: cust_a.id,
        subscription_id: sub_a.id,
        invoice_number: "INV-SORT-003",
        total_amount: Decimal::from(350_000),
        status: InvoiceStatus::Paid,
        due_date: Date::constant(2026, 12, 10),
    })
    .await?;

    app.get("/admin/invoices?sort=total_amount&dir=desc")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Invoices/Index")
        .equals("invoices.0.invoice_number", "INV-SORT-002")
        .equals("invoices.2.invoice_number", "INV-SORT-001");

    create!(Payment {
        invoice_id: inv_small.id,
        attempt_number: 1,
        payment_code: "PAY-CASH-1".to_string(),
        gateway: "manual_cash".to_string(),
        amount: Decimal::from(100_000),
        gateway_fee: Decimal::from(0),
        net_amount: Decimal::from(100_000),
        status: PaymentStatus::Paid,
        paid_at: Some(Timestamp::now()),
    })
    .await?;
    create!(Payment {
        invoice_id: inv_other.id,
        attempt_number: 1,
        payment_code: "PAY-QRIS-2".to_string(),
        gateway: "sumopod_qris".to_string(),
        amount: Decimal::from(350_000),
        gateway_fee: Decimal::from(2_500),
        net_amount: Decimal::from(347_500),
        status: PaymentStatus::Paid,
        paid_at: Some(Timestamp::now()),
    })
    .await?;

    app.get("/admin/finance?sort=amount&dir=desc")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Finance/Index")
        .equals("payments.0.payment_code", "PAY-QRIS-2")
        .equals("payments.1.payment_code", "PAY-CASH-1");

    app.get("/admin/finance?gateway=manual_cash&search=Zainal")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Finance/Index")
        .equals("pagination.total", 1)
        .equals("payments.0.payment_code", "PAY-CASH-1");

    // 4. Tickets (Admin & Portal): priority ranking sort + search + category filter
    create!(Ticket {
        ticket_number: "TKT-SORT-1".to_string(),
        customer_id: cust_z.id,
        subscription_id: Some(sub_z.id),
        category: "gangguan".to_string(),
        priority: "low".to_string(),
        subject: "Slow browsing".to_string(),
        description: "Minor slowdown".to_string(),
        status: "open".to_string(),
        created_at: Timestamp::now(),
        updated_at: Timestamp::now(),
    })
    .await?;
    create!(Ticket {
        ticket_number: "TKT-SORT-2".to_string(),
        customer_id: cust_z.id,
        subscription_id: Some(sub_z.id),
        category: "tagihan".to_string(),
        priority: "urgent".to_string(),
        subject: "Invoice question".to_string(),
        description: "Need clarification".to_string(),
        status: "open".to_string(),
        created_at: Timestamp::now(),
        updated_at: Timestamp::now(),
    })
    .await?;

    app.get("/admin/tickets?sort=priority&dir=desc&search=TKT-SORT")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Tickets/Index")
        .equals("tickets.0.ticket_number", "TKT-SORT-2")
        .equals("tickets.1.ticket_number", "TKT-SORT-1");

    app.get("/portal/tickets?category=tagihan&status=open&search=Invoice&sort=ticket_number&dir=asc")
        .acting_as(&portal_user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Portal/Tickets/Index")
        .equals("pagination.total", 1)
        .equals("tickets.0.ticket_number", "TKT-SORT-2");

    // 5. Portal Invoices: sort by total_amount
    app.get("/portal/invoices?sort=total_amount&dir=desc")
        .acting_as(&portal_user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Portal/Invoices/Index")
        .equals("invoices.0.invoice_number", inv_big.invoice_number)
        .equals("invoices.1.invoice_number", inv_small.invoice_number);

    // 6. Admin Webhooks: sort by http_status & search
    create!(PaymentWebhookLog {
        event_type: "payment.paid".to_string(),
        payment_code: Some("PAY-WH-200".to_string()),
        verification_method: "svix".to_string(),
        signature_valid: true,
        http_status_returned: 200,
        processing_status: "processed".to_string(),
        payload_json: json!({}),
        created_at: Some(Timestamp::now()),
    })
    .await?;
    create!(PaymentWebhookLog {
        event_type: "payment.failed".to_string(),
        payment_code: Some("PAY-WH-401".to_string()),
        verification_method: "svix".to_string(),
        signature_valid: false,
        http_status_returned: 401,
        processing_status: "rejected_invalid_auth".to_string(),
        error_message: Some("Invalid signature".to_string()),
        payload_json: json!({}),
        created_at: Some(Timestamp::now()),
    })
    .await?;

    app.get("/admin/webhooks?sort=http_status&dir=desc&search=PAY-WH")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Webhooks/Index")
        .equals("logs.0.payment_code", "PAY-WH-401")
        .equals("logs.1.payment_code", "PAY-WH-200");

    Ok(())
}
