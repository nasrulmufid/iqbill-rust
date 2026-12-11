use std::collections::HashMap;

use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde::Serialize;

use crate::models::{Customer, MikrotikRouter, Package, Subscription, SubscriptionStatus, User, UserRole};

#[laravel::query]
pub struct QuickSearchQuery {
    pub q: Option<String>,
}

#[derive(Serialize)]
pub struct QuickSearchItem {
    pub id: i64,
    pub customer_code: String,
    pub full_name: String,
    pub phone_whatsapp: String,
    pub status: Option<SubscriptionStatus>,
    pub package_name: Option<String>,
    pub router_name: Option<String>,
    pub static_ip: Option<String>,
    pub pppoe_usernames: Vec<String>,
    pub url: String,
    pub invoice_url: String,
}

#[derive(Serialize)]
pub struct QuickSearchResponse {
    pub query: String,
    pub is_recent: bool,
    pub can_view_detail: bool,
    pub results: Vec<QuickSearchItem>,
}

pub async fn index(
    Authenticated(actor): Authenticated<User>,
    Query(query): Query<QuickSearchQuery>,
) -> laravel::Result<Json<QuickSearchResponse>> {
    let raw_query = query.q.unwrap_or_default().trim().to_string();
    let term = raw_query.to_lowercase();
    let is_recent = term.is_empty();
    let can_view_detail = matches!(actor.role, UserRole::SuperAdmin | UserRole::Noc);

    let customers = Customer::query()
        .order_by(Customer::id.desc())
        .get()
        .await?;
    let subs = Subscription::query()
        .order_by(Subscription::id.desc())
        .get()
        .await?;
    let packages: HashMap<i64, String> = Package::all()
        .await?
        .into_iter()
        .map(|p| (p.id, p.name))
        .collect();
    let routers: HashMap<i64, String> = MikrotikRouter::all()
        .await?
        .into_iter()
        .map(|r| (r.id, r.name))
        .collect();

    let mut subs_by_customer: HashMap<i64, Vec<Subscription>> = HashMap::new();
    for s in subs {
        subs_by_customer.entry(s.customer_id).or_default().push(s);
    }

    let results: Vec<QuickSearchItem> = customers
        .into_iter()
        .filter_map(|c| {
            let customer_subs = subs_by_customer.remove(&c.id).unwrap_or_default();
            let usernames: Vec<String> = customer_subs
                .iter()
                .map(|s| s.service_username.clone())
                .collect();
            let static_ips: Vec<String> = customer_subs
                .iter()
                .filter_map(|s| s.static_ip_address.clone())
                .collect();

            if !is_recent {
                let matches = c.full_name.to_lowercase().contains(&term)
                    || c.customer_code.to_lowercase().contains(&term)
                    || c.phone_whatsapp.to_lowercase().contains(&term)
                    || usernames.iter().any(|u| u.to_lowercase().contains(&term))
                    || static_ips.iter().any(|ip| ip.to_lowercase().contains(&term));
                if !matches {
                    return None;
                }
            }

            let primary = customer_subs.first();
            let invoice_url = format!("/admin/invoices?search={}", c.customer_code);
            let url = if can_view_detail {
                format!("/admin/customers/{}", c.id)
            } else {
                invoice_url.clone()
            };

            Some(QuickSearchItem {
                id: c.id,
                customer_code: c.customer_code,
                full_name: c.full_name,
                phone_whatsapp: c.phone_whatsapp,
                status: primary.map(|s| s.status),
                package_name: primary.and_then(|s| packages.get(&s.package_id).cloned()),
                router_name: primary.and_then(|s| routers.get(&s.mikrotik_router_id).cloned()),
                static_ip: primary.and_then(|s| s.static_ip_address.clone()),
                pppoe_usernames: usernames,
                url,
                invoice_url,
            })
        })
        .take(10)
        .collect();

    Ok(Json(QuickSearchResponse {
        query: raw_query,
        is_recent,
        can_view_detail,
        results,
    }))
}
