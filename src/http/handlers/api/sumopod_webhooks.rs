use laravel::prelude::*;
use serde_json::{Value, json};

use crate::models::CompanySetting;
use crate::services::sumopod;

pub async fn store(request: Request) -> laravel::Result<Response> {
    let svix_id = request.header("svix-id").map(str::to_string);
    let svix_ts = request.header("svix-timestamp").map(str::to_string);
    let svix_sig = request.header("svix-signature").map(str::to_string);
    let header_token = request.header("x-webhook-token").map(str::to_string);
    let user_agent = request.header("user-agent").map(str::to_string);

    let raw_bytes: &[u8] = request.content().map(|b| b.as_ref()).unwrap_or(&[]);
    let raw_body = String::from_utf8_lossy(raw_bytes).to_string();

    let headers_json = json!({
        "svix-id": svix_id,
        "svix-timestamp": svix_ts,
        "user-agent": user_agent,
    });

    let settings = CompanySetting::current().await?;
    let verification = sumopod::verify_webhook(
        &raw_body,
        svix_id.as_deref(),
        svix_ts.as_deref(),
        svix_sig.as_deref(),
        header_token.as_deref(),
        &settings.sumopod_webhook_verification_mode,
        settings
            .sumopod_signing_secret_encrypted
            .as_deref()
            .map(String::as_str),
        settings
            .sumopod_webhook_token_encrypted
            .as_deref()
            .map(String::as_str),
    );

    if !verification.valid {
        let decoded: Option<Value> = if raw_body.len() <= 65536 {
            serde_json::from_str(&raw_body).ok()
        } else {
            None
        };
        let external_ref = decoded
            .as_ref()
            .and_then(|v| v["data"]["payment_id"].as_str())
            .map(|s| s.chars().take(100).collect::<String>());
        let payment_code = decoded
            .as_ref()
            .and_then(|v| v["data"]["order_id"].as_str())
            .map(|s| s.chars().take(60).collect::<String>());
        let event_type = decoded
            .as_ref()
            .and_then(|v| v["event_type"].as_str().or_else(|| v["type"].as_str()))
            .unwrap_or("unknown");

        let logged_payload = json!({
            "truncated": raw_body.len() > 8192,
            "byte_length": raw_body.len(),
            "preview": raw_body.chars().take(8192).collect::<String>(),
        });

        let _ = sumopod::record_webhook_log(
            None,
            external_ref.as_deref(),
            payment_code.as_deref(),
            event_type,
            verification.method,
            false,
            401,
            "rejected_invalid_auth",
            verification.reason.as_deref(),
            headers_json,
            logged_payload,
        )
        .await;

        return Ok(Json(json!({
            "received": false,
            "error": "invalid_webhook_signature",
        }))
        .with_status(401));
    }

    let payload: Value = match serde_json::from_str(&raw_body) {
        Ok(v) => v,
        Err(_) => {
            return Ok(Json(json!({
                "received": false,
                "error": "invalid_json",
            }))
            .with_status(400));
        }
    };

    let (status_code, body) = sumopod::settle_webhook(
        svix_id.as_deref(),
        headers_json,
        payload,
        verification.method,
    )
    .await?;

    Ok(Json(body).with_status(status_code))
}
