use laravel::testing::prelude::*;

#[laravel::test]
async fn the_health_endpoint_reports_ok(app: Application) {
    app.get("/api/health")
        .await
        .assert_ok()
        .assert_json_path("status", "ok")
        .assert_json_path("database", "connected");
}
