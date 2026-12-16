use laravel::testing::prelude::*;

#[laravel::test]
async fn the_health_endpoint_reports_ok(app: Application) {
    app.get("/api/health")
        .await
        .assert_ok()
        .assert_json_path("status", "ok")
        .assert_json_path("database", "connected");
}

#[test]
fn trusted_hosts_resolution_normalizes_and_preserves_app_url() {
    use app::config::hosts::TrustedHosts;

    let empty = TrustedHosts { hosts: None };
    assert_eq!(empty.resolve("http://203.0.113.10:8080"), None);

    let blank = TrustedHosts {
        hosts: Some("  ,  ".to_owned()),
    };
    assert_eq!(blank.resolve("http://203.0.113.10:8080"), None);

    let extra = TrustedHosts {
        hosts: Some("http://203.0.113.10:8080, *.isp.id".to_owned()),
    };
    assert_eq!(
        extra.resolve("https://billing.isp.id"),
        Some(vec![
            "203.0.113.10".to_owned(),
            "*.isp.id".to_owned(),
            "billing.isp.id".to_owned(),
        ])
    );

    let wildcard = TrustedHosts {
        hosts: Some("203.0.113.10, *".to_owned()),
    };
    assert_eq!(wildcard.resolve("https://billing.isp.id"), Some(vec!["*".to_owned()]));
}

#[tokio::test]
async fn production_accepts_hosts_from_app_trusted_hosts_and_rejects_untrusted() {
    let app = app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "production"),
            ("APP_DEBUG", "false"),
            ("APP_KEY", "base64:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA="),
            ("APP_URL", "https://billing.isp.id"),
            ("APP_TRUSTED_HOSTS", "203.0.113.10"),
            ("DB_CONNECTION", "sqlite"),
            ("DATABASE_URL", "sqlite::memory:"),
            ("CACHE_STORE", "memory"),
            ("SESSION_DRIVER", "memory"),
        ])
        .create();

    app.command("migrate --force").await.assert_successful();
    app.command("system:db-ready")
        .await
        .assert_successful()
        .assert_output_contains("0");

    app.get("/api/health")
        .header("host", "203.0.113.10:8080")
        .await
        .assert_ok();

    app.get("/api/health")
        .header("host", "billing.isp.id")
        .await
        .assert_ok();

    app.get("/api/health")
        .header("host", "evil.example")
        .await
        .assert_status(400);
}
