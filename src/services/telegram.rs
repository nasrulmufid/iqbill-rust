use laravel::http::client::{self, Attachment};
use serde_json::{Value, json};

use crate::models::{CompanySetting, Customer, Invoice, Package, Payment, Subscription};

pub async fn send_message(html_message: &str) -> (bool, String) {
    let Ok(settings) = CompanySetting::current().await else {
        return (false, "Unable to load company settings.".to_string());
    };
    if !settings.telegram_enabled {
        return (false, "Telegram Bot is not enabled.".to_string());
    }
    let (Some(token), Some(chat_id)) = (
        settings
            .telegram_bot_token_encrypted
            .as_deref()
            .filter(|s| !s.trim().is_empty()),
        settings
            .telegram_chat_id
            .as_deref()
            .filter(|s| !s.trim().is_empty()),
    ) else {
        return (false, "Telegram Bot token or Chat ID is missing.".to_string());
    };

    let url = format!("https://api.telegram.org/bot{token}/sendMessage");
    match client::post(&url)
        .redact_url()
        .json(json!({
            "chat_id": chat_id,
            "text": html_message,
            "parse_mode": "HTML",
            "disable_web_page_preview": true,
        }))
        .await
    {
        Ok(res) if res.successful() => (true, "Telegram message sent.".to_string()),
        Ok(res) => (
            false,
            format!("Telegram API returned HTTP {}.", res.status().as_u16()),
        ),
        Err(_) => (false, "Failed to reach Telegram API.".to_string()),
    }
}

pub async fn test_connection() -> (bool, String) {
    let Ok(settings) = CompanySetting::current().await else {
        return (false, "Unable to load company settings.".to_string());
    };
    let (Some(token), Some(chat_id)) = (
        settings
            .telegram_bot_token_encrypted
            .as_deref()
            .filter(|s| !s.trim().is_empty()),
        settings
            .telegram_chat_id
            .as_deref()
            .filter(|s| !s.trim().is_empty()),
    ) else {
        return (false, "Bot token or Chat ID is not configured.".to_string());
    };

    let me_url = format!("https://api.telegram.org/bot{token}/getMe");
    let me_res = match client::get(&me_url).redact_url().await {
        Ok(r) if r.successful() => r,
        Ok(r) => {
            return (
                false,
                format!(
                    "Invalid bot token or Telegram rejected request (HTTP {}).",
                    r.status().as_u16()
                ),
            );
        }
        Err(_) => return (false, "Failed to reach Telegram API.".to_string()),
    };

    let bot_username = me_res
        .json::<Value>()
        .ok()
        .and_then(|v| v["result"]["username"].as_str().map(str::to_string))
        .unwrap_or_else(|| "bot".to_string());

    let send_url = format!("https://api.telegram.org/bot{token}/sendMessage");
    let text = format!(
        "<b>[{}]</b> Telegram Bot connection test succeeded.",
        escape_html(&settings.company_name)
    );
    match client::post(&send_url)
        .redact_url()
        .json(json!({
            "chat_id": chat_id,
            "text": text,
            "parse_mode": "HTML",
        }))
        .await
    {
        Ok(res) if res.successful() => (
            true,
            format!("Connected to @{bot_username} and test message delivered."),
        ),
        Ok(res) => (
            false,
            format!(
                "Failed to send test message to chat_id (HTTP {}).",
                res.status().as_u16()
            ),
        ),
        Err(_) => (false, "Failed to reach Telegram API.".to_string()),
    }
}

pub async fn send_document(
    chat_id: &str,
    filename: &str,
    bytes: Vec<u8>,
    caption: &str,
) -> (bool, String) {
    let Ok(settings) = CompanySetting::current().await else {
        return (false, "Unable to load company settings.".to_string());
    };
    let Some(token) = settings
        .telegram_bot_token_encrypted
        .as_deref()
        .filter(|s| !s.trim().is_empty())
    else {
        return (false, "Telegram Bot token is not configured.".to_string());
    };

    let url = format!("https://api.telegram.org/bot{token}/sendDocument");
    let attachment = Attachment::from_data(bytes, filename);
    match client::post(&url)
        .redact_url()
        .attach("document", attachment)
        .form([
            ("chat_id", chat_id),
            ("caption", caption),
            ("parse_mode", "HTML"),
        ])
        .await
    {
        Ok(res) if res.successful() => (true, "Backup delivered to Telegram.".to_string()),
        Ok(res) => (
            false,
            format!("Telegram sendDocument failed (HTTP {}).", res.status().as_u16()),
        ),
        Err(_) => (false, "Failed to reach Telegram API.".to_string()),
    }
}

pub async fn notify_payment_received(payment: &Payment) {
    let Ok(settings) = CompanySetting::current().await else {
        return;
    };
    if !settings.telegram_enabled || !settings.telegram_notify_payment {
        return;
    }

    let invoice = Invoice::find(payment.invoice_id).await.ok().flatten();
    let customer = match &invoice {
        Some(inv) => Customer::find(inv.customer_id).await.ok().flatten(),
        None => None,
    };
    let package = match &invoice {
        Some(inv) => match Subscription::find(inv.subscription_id).await.ok().flatten() {
            Some(sub) => Package::find(sub.package_id).await.ok().flatten(),
            None => None,
        },
        None => None,
    };

    let method_label = if payment.gateway == "manual_cash" {
        "Manual Cash"
    } else {
        "Sumopod QRIS"
    };

    let text = format!(
        "<b>Payment Received ({method_label})</b>\nInvoice: <code>{}</code>\nPayment Code: <code>{}</code>\nCustomer: {}\nPackage: {}\nAmount: <b>Rp {}</b>",
        escape_html(invoice.as_ref().map_or("-", |i| i.invoice_number.as_str())),
        escape_html(&payment.payment_code),
        escape_html(customer.as_ref().map_or("-", |c| c.full_name.as_str())),
        escape_html(package.as_ref().map_or("-", |p| p.name.as_str())),
        payment.amount
    );

    let _ = send_message(&text).await;
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
