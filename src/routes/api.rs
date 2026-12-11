use laravel::prelude::*;

use crate::http::handlers::api::{health, sumopod_webhooks};

pub fn routes(route: &mut Router) {
    route.get("/health", health::show);
    route.post("/webhooks/sumopod", sumopod_webhooks::store);
}
