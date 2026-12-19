use laravel::prelude::*;
use serde::Serialize;

use crate::actions::billing::{self, StaticIpConflict};

#[laravel::query]
pub struct CheckStaticIpQuery {
    pub ip: Option<String>,
    pub exclude_subscription_id: Option<i64>,
}

#[derive(Serialize)]
pub struct CheckStaticIpResponse {
    pub status: &'static str,
    pub valid: bool,
    pub available: bool,
    pub ip: String,
    pub message: String,
    pub conflict: Option<StaticIpConflict>,
}

pub async fn show(
    Query(query): Query<CheckStaticIpQuery>,
) -> laravel::Result<Json<CheckStaticIpResponse>> {
    let trimmed = query.ip.as_deref().map(str::trim).unwrap_or("");
    if trimmed.is_empty() {
        return Ok(Json(CheckStaticIpResponse {
            status: "empty",
            valid: true,
            available: true,
            ip: String::new(),
            message: String::new(),
            conflict: None,
        }));
    }

    let Ok(parsed) = trimmed.parse::<std::net::IpAddr>() else {
        return Ok(Json(CheckStaticIpResponse {
            status: "invalid",
            valid: false,
            available: false,
            ip: trimmed.to_string(),
            message: "Format IPv4/IPv6 tidak valid.".to_string(),
            conflict: None,
        }));
    };
    let normalized = parsed.to_string();

    if let Some(conflict) =
        billing::find_static_ip_conflict(&normalized, query.exclude_subscription_id).await?
    {
        let message = format!(
            "IP {normalized} sudah dipakai oleh {} ({}, PPPoE: {}, Router: {}).",
            conflict.customer_name,
            conflict.customer_code,
            conflict.service_username,
            conflict.router_name,
        );
        return Ok(Json(CheckStaticIpResponse {
            status: "taken",
            valid: true,
            available: false,
            ip: normalized,
            message,
            conflict: Some(conflict),
        }));
    }

    Ok(Json(CheckStaticIpResponse {
        status: "available",
        valid: true,
        available: true,
        ip: normalized.clone(),
        message: format!("IP {normalized} tersedia dan belum dipakai customer lain."),
        conflict: None,
    }))
}
