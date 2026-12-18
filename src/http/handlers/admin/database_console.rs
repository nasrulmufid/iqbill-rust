use laravel::auth::Authenticated;
use laravel::config::Section;
use laravel::crypt;
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use laravel::str as lstr;
use serde_json::json;
use subtle::ConstantTimeEq;

use crate::config::phpmyadmin::PhpMyAdminConfig;
use crate::models::{AuditLog, User};

pub const SESSION_KEY_PMA_TOKEN: &str = "pma_access_token";
pub const AUDIT_PMA_SESSION_STARTED: &str = "database.phpmyadmin_session_started";
pub const AUDIT_PMA_SESSION_REVOKED: &str = "database.phpmyadmin_session_revoked";

#[derive(Debug, Clone)]
pub struct ActivePmaToken {
    pub token: String,
    pub expires_at: i64,
}

fn decode_and_validate_token(token: &str, expected_user_id: i64) -> Option<i64> {
    let plain = crypt::decrypt_string(token).ok()?;
    let mut parts = plain.splitn(3, ':');
    let uid = parts.next()?.parse::<i64>().ok()?;
    let expires_at = parts.next()?.parse::<i64>().ok()?;
    let nonce = parts.next()?;

    if uid != expected_user_id || nonce.len() < 16 {
        return None;
    }
    if laravel::now().timestamp().as_second() >= expires_at {
        return None;
    }

    Some(expires_at)
}

pub fn active_token_for(user: &User, request: &Request) -> Option<ActivePmaToken> {
    let session = request.session().ok()?;
    let token: String = session.get(SESSION_KEY_PMA_TOKEN)?;
    let expires_at = decode_and_validate_token(&token, user.id)?;
    Some(ActivePmaToken { token, expires_at })
}

pub fn verify_query_token(user: &User, request: &Request, candidate: &str) -> bool {
    let Some(active) = active_token_for(user, request) else {
        return false;
    };
    let matches_session: bool = active
        .token
        .as_bytes()
        .ct_eq(candidate.as_bytes())
        .into();
    matches_session && decode_and_validate_token(candidate, user.id).is_some()
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    pma: Section<PhpMyAdminConfig>,
    request: Request,
) -> laravel::Result<Page> {
    let now_secs = laravel::now().timestamp().as_second();
    let active = active_token_for(&user, &request);

    let (has_active_session, expires_at_label, remaining_seconds, token_preview) = match &active {
        Some(tok) => {
            let remaining = (tok.expires_at - now_secs).max(0);
            let expires_label = laravel::time::Timestamp::from_second(tok.expires_at)
                .ok()
                .and_then(|ts| ts.in_tz("Asia/Jakarta").ok())
                .map(|dt| dt.strftime("%Y-%m-%d %H:%M:%S WIB").to_string())
                .unwrap_or_else(|| tok.expires_at.to_string());
            let preview = if tok.token.len() > 18 {
                format!("{}…{}", &tok.token[..10], &tok.token[tok.token.len() - 6..])
            } else {
                "active".to_string()
            };
            (true, Some(expires_label), remaining, Some(preview))
        }
        None => (false, None, 0, None),
    };

    let app_url = laravel::config().app.url.trim_end_matches('/').to_string();

    Ok(inertia::render(
        "Admin/Database/Index",
        props! {
            pma => serde_json::json!({
                "enabled": pma.is_enabled(),
                "token_ttl_minutes": pma.token_ttl_minutes(),
                "has_active_session": has_active_session,
                "expires_at": expires_at_label,
                "remaining_seconds": remaining_seconds,
                "token_preview": token_preview,
                "phpmyadmin_path": "/admin/phpmyadmin/",
                "phpmyadmin_full_url": format!("{app_url}/admin/phpmyadmin/"),
            }),
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    pma: Section<PhpMyAdminConfig>,
    request: Request,
) -> laravel::Result<Redirect> {
    if !pma.is_enabled() {
        inertia::flash("error", "phpMyAdmin proxy is disabled in configuration.")?;
        return Ok(Redirect::back());
    }

    let ttl_minutes = pma.token_ttl_minutes();
    let now = laravel::now().timestamp();
    let expires_at = now.as_second() + ttl_minutes * 60;
    let nonce = lstr::random(32);
    let raw_payload = format!("{}:{expires_at}:{nonce}", user.id);
    let token = crypt::encrypt_string(&raw_payload)?;

    request.session()?.put(SESSION_KEY_PMA_TOKEN, &token);

    let ip = request.ip().to_string();
    create!(AuditLog {
        user_id: Some(user.id),
        action: AUDIT_PMA_SESSION_STARTED,
        auditable_type: "DatabaseConsole",
        auditable_id: user.id,
        old_values: None::<serde_json::Value>,
        new_values: Some(json!({
            "ttl_minutes": ttl_minutes,
            "expires_at": expires_at,
        })),
        ip_address: Some(ip),
        created_at: Some(now),
    })
    .await?;

    inertia::flash(
        "toast",
        format!(
            "SuperAdmin phpMyAdmin token activated for {ttl_minutes} minutes. Click Open phpMyAdmin to launch."
        ),
    )?;

    Ok(Redirect::back())
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    request: Request,
) -> laravel::Result<Redirect> {
    request.session()?.forget(SESSION_KEY_PMA_TOKEN);

    let now = laravel::now().timestamp();
    let ip = request.ip().to_string();
    create!(AuditLog {
        user_id: Some(user.id),
        action: AUDIT_PMA_SESSION_REVOKED,
        auditable_type: "DatabaseConsole",
        auditable_id: user.id,
        old_values: None::<serde_json::Value>,
        new_values: Some(json!({ "revoked": true })),
        ip_address: Some(ip),
        created_at: Some(now),
    })
    .await?;

    inertia::flash("toast", "SuperAdmin phpMyAdmin access token revoked.")?;
    Ok(Redirect::back())
}
