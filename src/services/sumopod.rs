use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use hmac::{Hmac, KeyInit, Mac};
use laravel::http::client;
use laravel::model::{create, update};
use laravel::numeric::Decimal;
use laravel::time::Timestamp;
use serde_json::{Value, json};
use sha2::Sha256;
use subtle::ConstantTimeEq;

use crate::actions::billing;
use crate::models::{
    CompanySetting, Customer, Invoice, InvoiceStatus, Payment, PaymentStatus, PaymentWebhookLog,
    Subscription, SubscriptionStatus,
};

type HmacSha256 = Hmac<Sha256>;

const TOLERANCE_SECONDS: i64 = 300;

#[derive(Debug, Clone)]
pub struct WebhookVerification {
    pub valid: bool,
    pub method: &'static str,
    pub reason: Option<String>,
}

#[allow(clippy::too_many_arguments)]
pub fn verify_webhook(
    raw_body: &str,
    svix_id: Option<&str>,
    svix_timestamp: Option<&str>,
    svix_signature: Option<&str>,
    header_token: Option<&str>,
    mode: &str,
    signing_secret: Option<&str>,
    webhook_token: Option<&str>,
) -> WebhookVerification {
    let has_secret = signing_secret.is_some_and(|s| !s.trim().is_empty());

    if mode == "signature" || (mode == "auto" && has_secret) {
        return verify_svix_signature(
            raw_body,
            svix_id,
            svix_timestamp,
            svix_signature,
            signing_secret,
        );
    }

    if mode == "token" || (mode == "auto" && header_token.is_some()) {
        return verify_static_token(header_token, webhook_token);
    }

    WebhookVerification {
        valid: false,
        method: "none",
        reason: Some("Missing webhook authentication headers.".to_string()),
    }
}

fn verify_svix_signature(
    raw_body: &str,
    svix_id: Option<&str>,
    svix_timestamp: Option<&str>,
    svix_signature: Option<&str>,
    signing_secret: Option<&str>,
) -> WebhookVerification {
    let (Some(id), Some(ts_str), Some(sig_header), Some(secret)) = (
        svix_id.filter(|s| !s.is_empty()),
        svix_timestamp.filter(|s| !s.is_empty()),
        svix_signature.filter(|s| !s.is_empty()),
        signing_secret.filter(|s| !s.is_empty()),
    ) else {
        return WebhookVerification {
            valid: false,
            method: "svix_hmac",
            reason: Some("Incomplete Svix headers or secret.".to_string()),
        };
    };

    let Ok(ts) = ts_str.parse::<i64>() else {
        return WebhookVerification {
            valid: false,
            method: "svix_hmac",
            reason: Some("Invalid Svix timestamp.".to_string()),
        };
    };

    let now_secs = laravel::now().timestamp().as_second();
    if (now_secs - ts).abs() > TOLERANCE_SECONDS {
        return WebhookVerification {
            valid: false,
            method: "svix_hmac",
            reason: Some("Timestamp outside tolerance window.".to_string()),
        };
    }

    let clean_secret = secret.strip_prefix("whsec_").unwrap_or(secret);
    let Ok(secret_bytes) = BASE64.decode(clean_secret) else {
        return WebhookVerification {
            valid: false,
            method: "svix_hmac",
            reason: Some("Invalid base64 signing secret.".to_string()),
        };
    };
    if secret_bytes.is_empty() {
        return WebhookVerification {
            valid: false,
            method: "svix_hmac",
            reason: Some("Empty signing secret.".to_string()),
        };
    }

    let signed_content = format!("{id}.{ts_str}.{raw_body}");
    let Ok(mut mac) = HmacSha256::new_from_slice(&secret_bytes) else {
        return WebhookVerification {
            valid: false,
            method: "svix_hmac",
            reason: Some("Failed to initialize HMAC.".to_string()),
        };
    };
    mac.update(signed_content.as_bytes());
    let expected = BASE64.encode(mac.finalize().into_bytes());

    for candidate in sig_header.split_whitespace() {
        if let Some(("v1", sig)) = candidate.split_once(',')
            && expected.as_bytes().ct_eq(sig.as_bytes()).into()
        {
            return WebhookVerification {
                valid: true,
                method: "svix_hmac",
                reason: None,
            };
        }
    }

    WebhookVerification {
        valid: false,
        method: "svix_hmac",
        reason: Some("HMAC signature mismatch.".to_string()),
    }
}

fn verify_static_token(
    header_token: Option<&str>,
    configured_token: Option<&str>,
) -> WebhookVerification {
    let (Some(provided), Some(expected)) = (
        header_token.filter(|s| !s.is_empty()),
        configured_token.filter(|s| !s.is_empty()),
    ) else {
        return WebhookVerification {
            valid: false,
            method: "webhook_token",
            reason: Some("Missing webhook token.".to_string()),
        };
    };

    if provided.as_bytes().ct_eq(expected.as_bytes()).into() {
        WebhookVerification {
            valid: true,
            method: "webhook_token",
            reason: None,
        }
    } else {
        WebhookVerification {
            valid: false,
            method: "webhook_token",
            reason: Some("Webhook token mismatch.".to_string()),
        }
    }
}

pub fn payments_endpoint(settings: &CompanySetting) -> String {
    if settings.sumopod_environment == "live" {
        settings
            .sumopod_live_base_url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(CompanySetting::DEFAULT_SUMOPOD_LIVE_BASE_URL)
            .to_string()
    } else {
        settings
            .sumopod_sandbox_base_url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(CompanySetting::DEFAULT_SUMOPOD_SANDBOX_BASE_URL)
            .to_string()
    }
}

pub async fn get_or_create_active_session(invoice: &Invoice) -> Result<Payment, String> {
    let now = laravel::now().timestamp();
    if let Ok(Some(existing)) = Payment::query()
        .filter(Payment::invoice_id.eq(invoice.id) & Payment::status.eq(PaymentStatus::Pending))
        .order_by(Payment::id.desc())
        .first()
        .await
        && existing.qris_expires_at.is_none_or(|exp| exp > now)
        && existing.payment_url.is_some()
    {
        return Ok(existing);
    }

    let settings = CompanySetting::current()
        .await
        .map_err(|e| format!("Failed loading settings: {e}"))?;

    let api_key = settings
        .sumopod_api_key_encrypted
        .as_deref()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Sumopod API key is not configured.".to_string())?;

    let endpoint = payments_endpoint(&settings);
    let prefix = if settings.payment_prefix.trim().is_empty() {
        "PAY"
    } else {
        settings.payment_prefix.trim()
    };
    let attempt = invoice.payment_attempt_count + 1;
    let payment_code = format!("{prefix}-{}-{attempt:02}", invoice.invoice_number);

    let app_url = laravel::config().app.url.trim_end_matches('/').to_string();
    let return_url = format!("{app_url}/bayar/{}", invoice.public_token);
    let amount_int = invoice
        .total_amount
        .to_string()
        .parse::<f64>()
        .unwrap_or(0.0)
        .round() as i64;

    let response = client::post(&endpoint)
        .accept_json()
        .header("x-api-key", api_key)
        .json(json!({
            "order_id": payment_code,
            "amount": amount_int,
            "currency": "IDR",
            "expires_in_hours": 24,
            "success_return_url": return_url,
            "cancel_return_url": return_url,
            "payment_method_type_code": "QRIS",
        }))
        .await
        .map_err(|e| format!("Failed to connect to Sumopod API: {e}"))?;

    if !response.successful() {
        return Err(format!(
            "Sumopod API returned HTTP {}: {}",
            response.status().as_u16(),
            response.text()
        ));
    }

    let data: Value = response
        .json()
        .map_err(|e| format!("Invalid Sumopod JSON response: {e}"))?;

    let payment_id = data["payment_id"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Sumopod response missing payment_id.".to_string())?
        .to_string();
    let payment_url = data["payment_link_url"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Sumopod response missing payment_link_url.".to_string())?
        .to_string();
    let qris_string = data["payment_code"].as_str().map(str::to_string);
    let expires_at = data["expires_at"]
        .as_str()
        .and_then(|s| s.parse::<Timestamp>().ok());

    let invoice_amount_f = invoice.total_amount.to_string().parse::<f64>().unwrap_or(0.0);
    let expected_invoice_int = invoice_amount_f.round() as i64;
    let fee_f = data["fee"].as_f64().map(|f| f.max(0.0)).unwrap_or(0.0);
    let response_amount_f = data["amount"].as_f64().unwrap_or(invoice_amount_f);
    let response_net_f = data["net_amount"].as_f64();

    // When Sumopod passes gateway fees to the customer, Sumopod charges
    // amount = invoice_total + fee and settles net_amount = invoice_total.
    let is_gateway_fee_added_on_top = response_net_f.is_some_and(|net| {
        fee_f > 0.0
            && (net.round() as i64 - expected_invoice_int).abs() <= 1
            && (response_amount_f.round() as i64 - (net + fee_f).round() as i64).abs() <= 1
    });

    let payment_amount = if is_gateway_fee_added_on_top {
        Decimal::from(response_amount_f.round() as i64)
    } else {
        invoice.total_amount.clone()
    };
    let gateway_fee = Decimal::from(fee_f.round() as i64);
    let net_amount = match response_net_f {
        Some(net) => Decimal::from(net.round() as i64),
        None => Decimal::from(
            (payment_amount.to_string().parse::<f64>().unwrap_or(0.0) - fee_f)
                .max(0.0)
                .round() as i64,
        ),
    };

    let payment = create!(Payment {
        invoice_id: invoice.id,
        attempt_number: attempt,
        payment_code,
        external_reference: Some(payment_id),
        gateway: "sumopod_qris",
        amount: payment_amount,
        gateway_fee,
        net_amount,
        qris_string,
        payment_url: Some(payment_url),
        qris_expires_at: expires_at,
        status: PaymentStatus::Pending,
        paid_at: None::<Timestamp>,
        settled_at: None::<Timestamp>,
        recorded_by_user_id: None::<i64>,
    })
    .await
    .map_err(|e| format!("Failed persisting payment session: {e}"))?;

    let mut inv = Invoice::find_or_fail(invoice.id)
        .await
        .map_err(|e| format!("Invoice reload error: {e}"))?;
    let _ = update!(inv {
        payment_attempt_count: attempt,
    })
    .await;

    Ok(payment)
}

pub async fn test_connection() -> (bool, String) {
    let Ok(settings) = CompanySetting::current().await else {
        return (false, "Unable to load company settings.".to_string());
    };
    let Some(api_key) = settings
        .sumopod_api_key_encrypted
        .as_deref()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
    else {
        return (false, "Sumopod API key is not configured.".to_string());
    };

    let endpoint = payments_endpoint(&settings);
    match client::get(&endpoint)
        .accept_json()
        .header("x-api-key", api_key)
        .await
    {
        Ok(res) if res.status().as_u16() < 500 && res.status().as_u16() != 401 && res.status().as_u16() != 403 => (
            true,
            format!(
                "Sumopod ({}) endpoint reachable (HTTP {}).",
                settings.sumopod_environment,
                res.status().as_u16()
            ),
        ),
        Ok(res) => (
            false,
            format!(
                "Sumopod API rejected credentials or returned HTTP {}.",
                res.status().as_u16()
            ),
        ),
        Err(e) => (false, format!("Connection failed: {e}")),
    }
}

pub async fn settle_webhook(
    svix_id: Option<&str>,
    headers_json: Value,
    payload: Value,
    verification_method: &str,
) -> laravel::Result<(u16, Value)> {
    let event_type = payload["event_type"]
        .as_str()
        .map(str::trim)
        .unwrap_or("")
        .to_string();
    let data = &payload["data"];
    let external_ref = data["payment_id"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let order_id = data["order_id"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    if let Some(sid) = svix_id.filter(|s| !s.is_empty()) {
        let already = PaymentWebhookLog::query()
            .filter(
                PaymentWebhookLog::svix_id.eq(sid)
                    & (PaymentWebhookLog::processing_status.eq("processed")
                        | PaymentWebhookLog::processing_status.eq("late_settled")
                        | PaymentWebhookLog::processing_status.eq("duplicate_ignored")),
            )
            .exists()
            .await?;
        if already {
            return Ok((200, json!({ "received": true, "status": "duplicate_ignored" })));
        }
    }

    if event_type == "payment.test" {
        record_webhook_log(
            svix_id,
            external_ref.as_deref(),
            order_id.as_deref(),
            &event_type,
            verification_method,
            true,
            200,
            "processed",
            None,
            headers_json,
            payload,
        )
        .await?;
        return Ok((200, json!({ "received": true, "status": "test_ok" })));
    }

    if event_type.is_empty() || (external_ref.is_none() && order_id.is_none()) {
        record_webhook_log(
            None,
            external_ref.as_deref(),
            order_id.as_deref(),
            if event_type.is_empty() { "unknown" } else { &event_type },
            verification_method,
            true,
            422,
            "failed",
            Some("Missing event_type or payment identifier."),
            headers_json,
            payload,
        )
        .await?;
        return Ok((422, json!({ "received": false, "error": "invalid_payload" })));
    }

    if event_type == "payment.completed" {
        let payment = find_sumopod_payment(external_ref.as_deref(), order_id.as_deref()).await?;
        let Some(mut payment) = payment else {
            record_webhook_log(
                svix_id,
                external_ref.as_deref(),
                order_id.as_deref(),
                &event_type,
                verification_method,
                true,
                200,
                "failed",
                Some("Payment record not found."),
                headers_json,
                payload,
            )
            .await?;
            return Ok((200, json!({ "received": true, "status": "payment_not_found" })));
        };

        let mut invoice = Invoice::find_or_fail(payment.invoice_id).await?;
        if invoice.status == InvoiceStatus::Cancelled
            || matches!(payment.status, PaymentStatus::Failed | PaymentStatus::Cancelled)
        {
            record_webhook_log(
                svix_id,
                external_ref.as_deref(),
                order_id.as_deref(),
                &event_type,
                verification_method,
                true,
                200,
                "failed",
                Some("Cannot settle cancelled invoice or failed/cancelled payment."),
                headers_json,
                payload,
            )
            .await?;
            return Ok((200, json!({ "received": true, "status": "ignored_terminal_state" })));
        }

        if let Some(curr) = data["currency"].as_str()
            && !curr.eq_ignore_ascii_case("IDR")
        {
            record_webhook_log(
                svix_id,
                external_ref.as_deref(),
                order_id.as_deref(),
                &event_type,
                verification_method,
                true,
                422,
                "failed",
                Some("Currency mismatch: expected IDR."),
                headers_json,
                payload,
            )
            .await?;
            return Ok((422, json!({ "received": false, "error": "currency_mismatch" })));
        }

        let mut pass_through_fee_match = false;
        if let Some(paid_amt) = data["amount"].as_f64() {
            let incoming_amount = paid_amt.round() as i64;
            let expected_payment_amount = payment
                .amount
                .to_string()
                .parse::<f64>()
                .unwrap_or(0.0)
                .round() as i64;
            let expected_invoice_amount = invoice
                .total_amount
                .to_string()
                .parse::<f64>()
                .unwrap_or(0.0)
                .round() as i64;
            let incoming_fee_int = data["fee"].as_f64().map(|f| f.round() as i64);
            let incoming_net_int = data["net_amount"].as_f64().map(|n| n.round() as i64);

            let exact_payment_match = (incoming_amount - expected_payment_amount).abs() <= 1;
            pass_through_fee_match = !exact_payment_match
                && incoming_fee_int.is_some_and(|f| f >= 0)
                && incoming_net_int.is_some_and(|n| (n - expected_invoice_amount).abs() <= 1)
                && (incoming_amount - (incoming_net_int.unwrap_or(0) + incoming_fee_int.unwrap_or(0)))
                    .abs()
                    <= 1;

            if !exact_payment_match && !pass_through_fee_match {
                let err_msg = format!(
                    "Amount mismatch: expected {expected_payment_amount}, got {incoming_amount}."
                );
                record_webhook_log(
                    svix_id,
                    external_ref.as_deref(),
                    order_id.as_deref(),
                    &event_type,
                    verification_method,
                    true,
                    422,
                    "failed",
                    Some(&err_msg),
                    headers_json,
                    payload,
                )
                .await?;
                return Ok((422, json!({ "received": false, "error": "amount_mismatch" })));
            }
        }

        if invoice.status == InvoiceStatus::Paid || payment.status == PaymentStatus::Paid {
            record_webhook_log(
                svix_id,
                external_ref.as_deref(),
                order_id.as_deref(),
                &event_type,
                verification_method,
                true,
                200,
                "duplicate_ignored",
                None,
                headers_json,
                payload,
            )
            .await?;
            return Ok((200, json!({ "received": true, "status": "duplicate_ignored" })));
        }

        let was_expired = payment.status == PaymentStatus::Expired;
        let now = laravel::now().timestamp();
        let settled_gross = if pass_through_fee_match
            && let Some(paid_amt) = data["amount"].as_f64()
        {
            Decimal::from(paid_amt.round() as i64)
        } else {
            payment.amount.clone()
        };
        let fee = data["fee"]
            .as_f64()
            .map(|f| Decimal::from(f.round() as i64))
            .unwrap_or_else(|| payment.gateway_fee.clone());
        let net = data["net_amount"]
            .as_f64()
            .map(|f| Decimal::from(f.round() as i64))
            .unwrap_or_else(|| settled_gross.clone() - fee.clone());
        let paid_at_ts = data["paid_at"]
            .as_str()
            .and_then(|s| s.parse::<Timestamp>().ok())
            .unwrap_or(now);
        let settled_at_ts = data["settled_at"]
            .as_str()
            .and_then(|s| s.parse::<Timestamp>().ok())
            .unwrap_or(now);

        update!(payment {
            amount: settled_gross,
            status: PaymentStatus::Paid,
            gateway_fee: fee,
            net_amount: net,
            paid_at: Some(paid_at_ts),
            settled_at: Some(settled_at_ts),
        })
        .await?;

        update!(invoice {
            status: InvoiceStatus::Paid,
            paid_at: Some(now),
        })
        .await?;

        // Cancel sibling pending attempts on this invoice
        let siblings = Payment::query()
            .filter(
                Payment::invoice_id.eq(invoice.id)
                    & Payment::status.eq(PaymentStatus::Pending)
                    & Payment::id.ne(payment.id),
            )
            .get()
            .await?;
        for mut sib in siblings {
            let _ = update!(sib {
                status: PaymentStatus::Cancelled,
            })
            .await;
        }

        let mut sub = Subscription::find_or_fail(invoice.subscription_id).await?;
        let next_billing = billing::add_days(invoice.billing_period_end, 1);
        let resolved_next = if sub.next_billing_date > next_billing {
            sub.next_billing_date
        } else {
            next_billing
        };

        if matches!(
            sub.status,
            SubscriptionStatus::Isolated | SubscriptionStatus::PendingInstallation
        ) {
            let activated = sub.activated_at.unwrap_or(now);
            update!(sub {
                status: SubscriptionStatus::Active,
                activated_at: Some(activated),
                isolated_at: None::<Timestamp>,
                next_billing_date: resolved_next,
                mikrotik_sync_status: "pending",
                mikrotik_pending_action: Some("restore".to_string()),
                mikrotik_pending_invoice_id: Some(invoice.id),
                mikrotik_pending_notify: true,
            })
            .await?;
            let _ = laravel::queue::dispatch(crate::jobs::MikrotikProvisioningJob {
                subscription_id: sub.id,
                action: "restore".to_string(),
                triggered_by: "webhook_paid".to_string(),
            })
            .await;
        } else {
            update!(sub {
                next_billing_date: resolved_next,
            })
            .await?;
        }

        let final_status = if was_expired {
            "late_settled"
        } else {
            "processed"
        };

        record_webhook_log(
            svix_id,
            external_ref.as_deref(),
            order_id.as_deref(),
            &event_type,
            verification_method,
            true,
            200,
            final_status,
            None,
            headers_json,
            payload,
        )
        .await?;

        crate::services::telegram::notify_payment_received(&payment).await;

        if let Ok(settings) = CompanySetting::current().await
            && settings
                .wa_gateway_url
                .as_deref()
                .is_some_and(|u| !u.trim().is_empty())
            && let Ok(Some(customer)) = Customer::find(invoice.customer_id).await
        {
            let _ = crate::services::gowa::send_template_notification(
                &customer,
                "payment_receipt",
                Some(&invoice),
            )
            .await;
        }

        return Ok((200, json!({ "received": true, "status": final_status })));
    }

    if matches!(event_type.as_str(), "payment.failed" | "payment.expired") {
        if let Some(mut payment) =
            find_sumopod_payment(external_ref.as_deref(), order_id.as_deref()).await?
            && payment.status == PaymentStatus::Pending
        {
            let target = if event_type == "payment.expired" {
                PaymentStatus::Expired
            } else {
                PaymentStatus::Failed
            };
            update!(payment { status: target }).await?;
        }

        record_webhook_log(
            svix_id,
            external_ref.as_deref(),
            order_id.as_deref(),
            &event_type,
            verification_method,
            true,
            200,
            "processed",
            None,
            headers_json,
            payload,
        )
        .await?;

        return Ok((200, json!({ "received": true, "status": "processed" })));
    }

    record_webhook_log(
        svix_id,
        external_ref.as_deref(),
        order_id.as_deref(),
        &event_type,
        verification_method,
        true,
        200,
        "processed",
        None,
        headers_json,
        payload,
    )
    .await?;

    Ok((200, json!({ "received": true, "status": "processed" })))
}

async fn find_sumopod_payment(
    external_ref: Option<&str>,
    order_id: Option<&str>,
) -> laravel::Result<Option<Payment>> {
    let base = Payment::gateway.eq("sumopod_qris");
    match (external_ref, order_id) {
        (Some(ext), Some(code)) => {
            Payment::query()
                .filter(base & Payment::external_reference.eq(ext) & Payment::payment_code.eq(code))
                .first()
                .await
        }
        (Some(ext), None) => {
            Payment::query()
                .filter(base & Payment::external_reference.eq(ext))
                .first()
                .await
        }
        (None, Some(code)) => {
            Payment::query()
                .filter(base & Payment::payment_code.eq(code))
                .first()
                .await
        }
        (None, None) => Ok(None),
    }
}

#[allow(clippy::too_many_arguments)]
pub async fn record_webhook_log(
    svix_id: Option<&str>,
    external_reference: Option<&str>,
    payment_code: Option<&str>,
    event_type: &str,
    verification_method: &str,
    signature_valid: bool,
    http_status_returned: i32,
    processing_status: &str,
    error_message: Option<&str>,
    headers_json: Value,
    payload_json: Value,
) -> laravel::Result<PaymentWebhookLog> {
    let now = laravel::now().timestamp();
    if let Some(sid) = svix_id.filter(|s| !s.is_empty())
        && let Some(mut existing) = PaymentWebhookLog::query()
            .filter(PaymentWebhookLog::svix_id.eq(sid))
            .first()
            .await?
    {
        update!(existing {
            external_reference: external_reference.map(str::to_string),
            payment_code: payment_code.map(str::to_string),
            event_type: event_type.to_string(),
            verification_method: verification_method.to_string(),
            signature_valid,
            http_status_returned,
            processing_status: processing_status.to_string(),
            error_message: error_message.map(str::to_string),
            headers_json: Some(headers_json),
            payload_json,
            processed_at: Some(now),
        })
        .await?;
        return Ok(existing);
    }

    create!(PaymentWebhookLog {
        svix_id: svix_id.map(str::to_string),
        external_reference: external_reference.map(str::to_string),
        payment_code: payment_code.map(str::to_string),
        event_type: event_type.to_string(),
        verification_method: verification_method.to_string(),
        signature_valid,
        http_status_returned,
        processing_status: processing_status.to_string(),
        error_message: error_message.map(str::to_string),
        headers_json: Some(headers_json),
        payload_json,
        processed_at: Some(now),
        created_at: Some(now),
    })
    .await
}
