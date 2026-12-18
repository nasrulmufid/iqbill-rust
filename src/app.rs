use laravel::cookie::EncryptCookies;
use laravel::foundation::ApplicationBuilder;
use laravel::http::middleware::PreventRequestForgery;
use laravel::{Application, inertia, model};

use crate::config::hosts::TrustedHosts;
use crate::http::middleware::{HandleInertiaRequests, security_headers};
use crate::models::User;
use crate::routes;

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
        .with_middleware(|middleware, config| {
            middleware.trust_proxies([
                "127.0.0.1/32",
                "::1/128",
                "10.0.0.0/8",
                "172.16.0.0/12",
                "192.168.0.0/16",
            ]);
            if let Some(hosts) = config.section::<TrustedHosts>().resolve(&config.app.url) {
                middleware.trust_hosts(hosts);
            }
            middleware.replace(
                PreventRequestForgery::new().except(["admin/phpmyadmin", "admin/phpmyadmin/*"]),
            );
            middleware.replace(EncryptCookies::except([
                "phpMyAdmin",
                "pma_lang",
                "pma_collation_connection",
                "pmaUser-1",
                "pmaPass-1",
                "pmaAuth-1",
            ]));
            middleware.web(|web| {
                web.append(security_headers)
                    .append(inertia::middleware(HandleInertiaRequests));
            });
        })
}

pub fn create() -> Application {
    configure().create()
}
