use app::models::{AuditLog, CompanySetting, Customer, NotificationTemplate, Package, User, UserRole};
use app::seeders;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn guests_are_redirected_from_home_to_login(app: Application) {
    app.get("/").await.assert_redirect_to("/login");
    app.get("/admin/dashboard").await.assert_redirect_to("/login");
    app.get("/portal/dashboard").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn staff_can_log_in_with_email_and_access_admin_dashboard(
    app: Application,
) -> laravel::Result<()> {
    let admin = User::factory()
        .super_admin()
        .state(|u, _| u.email(Some("boss@iqbill.test".to_string())))
        .create()
        .await?;

    app.post("/login")
        .form([("email", "boss@iqbill.test"), ("password", "password")])
        .await
        .assert_redirect_to("/admin/dashboard");

    app.get("/admin/dashboard")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Dashboard")
        .has("metrics");

    Ok(())
}

#[laravel::test]
async fn customer_can_log_in_with_username_and_is_blocked_from_admin(
    app: Application,
) -> laravel::Result<()> {
    let user = create!(User::factory().customer() {
        email: None::<String>,
        username: Some("pelanggan01".to_string()),
        password: "password",
    })
    .await?;

    create!(Customer::factory() {
        user_id: Some(user.id),
        full_name: "Budi Santoso",
    })
    .await?;

    app.post("/login")
        .form([("email", "pelanggan01"), ("password", "password")])
        .await
        .assert_redirect_to("/portal/dashboard");

    app.get("/portal/dashboard")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Portal/Dashboard")
        .has("customer")
        .has("subscriptions")
        .has("total_month_bytes");

    app.get("/admin/dashboard")
        .acting_as(&user)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn inactive_user_cannot_log_in(app: Application) -> laravel::Result<()> {
    let _user = create!(User::factory().inactive() {
        email: Some("inactive@iqbill.test".to_string()),
        password: "password",
    })
    .await?;

    app.post("/login")
        .form([("email", "inactive@iqbill.test"), ("password", "password")])
        .await
        .assert_redirect()
        .assert_invalid(&["email"]);

    Ok(())
}

#[laravel::test]
async fn super_admin_with_must_change_password_is_forced_to_update_before_dashboard(
    app: Application,
) -> laravel::Result<()> {
    let admin = User::factory().must_change_password().create().await?;

    app.get("/admin/dashboard")
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/setup-password");

    app.get("/admin/setup-password")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Auth/ForcePasswordChange");

    // Reject weak/short password
    app.put("/admin/setup-password")
        .acting_as(&admin)
        .form([
            ("current_password", "password"),
            ("password", "short1"),
            ("password_confirmation", "short1"),
        ])
        .await
        .assert_redirect()
        .assert_invalid(&["password"]);

    // Accept strong >=12 alphanumeric password
    app.put("/admin/setup-password")
        .acting_as(&admin)
        .form([
            ("current_password", "password"),
            ("password", "SuperSecure2026!"),
            ("password_confirmation", "SuperSecure2026!"),
        ])
        .await
        .assert_redirect_to("/admin/dashboard");

    let updated = User::find_or_fail(admin.id).await?;
    assert!(!updated.must_change_password);
    assert!(updated.password_changed_at.is_some());

    let audit_exists = AuditLog::query()
        .filter(
            AuditLog::user_id.eq(admin.id)
                & AuditLog::action.eq("super_admin_initial_password_changed"),
        )
        .exists()
        .await?;
    assert!(audit_exists);

    app.get("/admin/dashboard")
        .acting_as(&updated)
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn database_seeder_populates_iqbill_defaults_idempotently(
    app: Application,
) -> laravel::Result<()> {
    app.seed(seeders::database).await;
    app.seed(seeders::database).await;

    assert_eq!(CompanySetting::query().count().await?, 1);
    assert_eq!(Package::query().count().await?, 3);
    assert_eq!(NotificationTemplate::query().count().await?, 8);
    assert_eq!(
        User::query()
            .filter(User::role.eq(UserRole::SuperAdmin))
            .count()
            .await?,
        1
    );

    Ok(())
}
