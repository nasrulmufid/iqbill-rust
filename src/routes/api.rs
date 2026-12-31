use laravel::auth::Authenticate;
use laravel::prelude::*;

use crate::http::guards::ApiTokens;
use crate::http::handlers::api::{health, sumopod_webhooks, v1};
use crate::http::middleware::ensure_roles;
use crate::models::UserRole;

const STAFF_ROLES: &[UserRole] = &[UserRole::SuperAdmin, UserRole::Finance, UserRole::Noc];
const FINANCE_ROLES: &[UserRole] = &[UserRole::SuperAdmin, UserRole::Finance];
const NOC_ROLES: &[UserRole] = &[UserRole::SuperAdmin, UserRole::Noc];

pub fn routes(route: &mut Router) {
    route.get("/health", health::show);
    route.post("/webhooks/sumopod", sumopod_webhooks::store);

    route.prefix("/v1").group(|route| {
        route.post("/auth/login", v1::auth_tokens::store);

        route.middleware(Authenticate::via::<ApiTokens>()).group(|route| {
            route.get("/auth/me", v1::auth_tokens::show);
            route.post("/auth/logout", v1::auth_tokens::destroy);

            route
                .prefix("/admin")
                .middleware(ensure_roles(STAFF_ROLES))
                .group(|route| {
                    route.get("/dashboard", v1::dashboard::show);
                    route.get("/customers", v1::customers::index);
                    route.get("/customers/{customer}", v1::customers::show);
                    route.get("/invoices", v1::invoices::index);

                    route.get("/tickets", v1::tickets::index);
                    route.get("/tickets/{ticket}", v1::tickets::show);
                    route.post("/tickets/{ticket}/claim", v1::ticket_claims::store);
                    route.post("/tickets/{ticket}/reply", v1::ticket_replies::store);
                    route.patch("/tickets/{ticket}/status", v1::tickets::update);

                    route.middleware(ensure_roles(FINANCE_ROLES)).group(|route| {
                        route.post("/invoices/{invoice}/manual-payment", v1::invoice_manual_payments::store);
                    });

                    route.middleware(ensure_roles(NOC_ROLES)).group(|route| {
                        route.post("/customers", v1::customers::store);
                        route.post(
                            "/subscriptions/{subscription}/provision",
                            v1::subscription_provisions::store,
                        );
                        route.get("/mikrotik/pppoe", v1::mikrotik_pppoe::index);
                        route.get("/mikrotik/pppoe/traffic", v1::mikrotik_traffic::show);
                        route.post("/mikrotik/pppoe/disconnect", v1::mikrotik_pppoe::destroy);
                        route.post(
                            "/mikrotik/{mikrotik_router}/reconcile",
                            v1::mikrotik_reconciliations::store,
                        );
                    });
                });
        });
    });
}
