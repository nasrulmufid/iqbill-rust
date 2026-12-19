use std::collections::HashMap;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use laravel::http::client;
use laravel::model::{create, update};
use laravel::time::Timestamp;
use serde::Serialize;
use serde_json::{Value, json};

use crate::actions::billing;
use crate::models::{
    CompanySetting, Customer, Invoice, InvoiceStatus, NotificationTemplate, Package, Subscription,
    SubscriptionStatus, User, WhatsappBroadcast, WhatsappNotificationLog,
};

const MAX_QR_IMAGE_BYTES: usize = 2 * 1024 * 1024;
const DEFAULT_DEVICE_ID: &str = "iqbill";

#[derive(Debug, Clone, Serialize)]
pub struct GowaDevice {
    pub id: String,
    pub name: String,
    pub status: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct GowaStatus {
    pub ok: bool,
    pub devices: Vec<GowaDevice>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct QrLoginResult {
    pub ok: bool,
    pub qr_data_uri: Option<String>,
    pub qr_link: Option<String>,
    pub duration: Option<u64>,
    pub device_id: Option<String>,
    pub message: String,
}

struct EnsureDeviceResult {
    ok: bool,
    not_found: bool,
    device_id: Option<String>,
    devices: Vec<GowaDevice>,
    error: Option<String>,
}

fn apply_auth(
    mut req: client::PendingRequest,
    settings: &CompanySetting,
    device_override: Option<Option<&str>>,
) -> client::PendingRequest {
    if let Some(u) = settings
        .wa_basic_auth_user
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let p = settings
            .wa_basic_auth_password_encrypted
            .as_deref()
            .map_or("", String::as_str);
        req = req.basic_auth(u, p);
    } else if let Some(tok) = settings
        .wa_api_token_encrypted
        .as_deref()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
    {
        req = req.token(tok);
    }

    let device_id = match device_override {
        Some(explicit) => explicit.map(str::trim).filter(|s| !s.is_empty()),
        None => settings
            .wa_device_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    };

    if let Some(dev) = device_id {
        req = req.header("X-Device-Id", dev);
    }

    req
}

fn endpoint(settings: &CompanySetting, path: &str) -> Option<String> {
    let base = settings
        .wa_gateway_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())?
        .trim_end_matches('/');
    Some(format!("{base}{path}"))
}

fn is_device_lookup_error(status: u16) -> bool {
    status == 400 || status == 404
}

fn format_gowa_error(prefix: &str, res: &client::Response) -> String {
    let code = res.status().as_u16();
    if let Ok(json) = res.json::<Value>()
        && let Some(msg) = json["message"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
    {
        return format!("{prefix} (HTTP {code}): {msg}");
    }
    format!("{prefix} (HTTP {code}).")
}

fn normalize_devices(results: &[Value]) -> Vec<GowaDevice> {
    results
        .iter()
        .filter_map(|d| {
            let obj = d.as_object()?;
            let id = obj
                .get("device_id")
                .or_else(|| obj.get("id"))
                .or_else(|| obj.get("device"))
                .or_else(|| obj.get("jid"))
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("default")
                .to_string();

            let name = obj
                .get("push_name")
                .or_else(|| obj.get("display_name"))
                .or_else(|| obj.get("name"))
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| id.clone());

            let jid_present = obj
                .get("jid")
                .and_then(Value::as_str)
                .map(str::trim)
                .is_some_and(|s| !s.is_empty());

            let status = obj
                .get("status")
                .or_else(|| obj.get("state"))
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| {
                    if jid_present {
                        "connected".to_string()
                    } else {
                        "disconnected".to_string()
                    }
                });

            Some(GowaDevice { id, name, status })
        })
        .collect()
}

fn allowed_qr_mime(content_type: Option<&str>) -> Option<&'static str> {
    let mime = content_type?.split(';').next()?.trim().to_ascii_lowercase();
    match mime.as_str() {
        "image/png" => Some("image/png"),
        "image/jpeg" => Some("image/jpeg"),
        "image/webp" => Some("image/webp"),
        _ => None,
    }
}

fn split_origin(url: &str) -> Option<(String, String, u16, String)> {
    let (scheme_raw, rest) = url.split_once("://")?;
    let scheme = scheme_raw.to_ascii_lowercase();
    if scheme != "http" && scheme != "https" {
        return None;
    }

    let (authority, path_and_query) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };

    if authority.is_empty() || authority.contains('@') {
        return None;
    }

    let default_port = if scheme == "https" { 443 } else { 80 };
    let (host, port) = if let Some(stripped) = authority.strip_prefix('[') {
        let (h, tail) = stripped.split_once(']')?;
        let p = if let Some(port_str) = tail.strip_prefix(':') {
            port_str.parse::<u16>().ok()?
        } else if tail.is_empty() {
            default_port
        } else {
            return None;
        };
        (format!("[{}]", h.to_ascii_lowercase()), p)
    } else if let Some((h, port_str)) = authority.rsplit_once(':') {
        (h.to_ascii_lowercase(), port_str.parse::<u16>().ok()?)
    } else {
        (authority.to_ascii_lowercase(), default_port)
    };

    Some((scheme, host, port, path_and_query.to_string()))
}

fn resolve_asset_url(settings: &CompanySetting, raw_url: &str) -> Option<String> {
    let base = settings
        .wa_gateway_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())?
        .trim_end_matches('/');
    let url = raw_url.trim();
    if url.is_empty() || url.starts_with("//") || url.contains(['\r', '\n']) {
        return None;
    }

    let (base_scheme, base_host, base_port, _) = split_origin(base)?;

    if url.starts_with('/') {
        return Some(format!("{base}{url}"));
    }

    let (scheme, host, port, path_and_query) = split_origin(url)?;
    let is_loopback = matches!(
        host.as_str(),
        "localhost" | "127.0.0.1" | "0.0.0.0" | "::1" | "[::1]"
    );

    if is_loopback || (scheme == base_scheme && host == base_host && port == base_port) {
        return Some(format!("{base}{path_and_query}"));
    }

    None
}

async fn persist_resolved_device_id(settings: &CompanySetting, device_id: &str) {
    let existing = settings
        .wa_device_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if existing.is_none() && !device_id.trim().is_empty() {
        let mut s = settings.clone();
        let _ = update!(s {
            wa_device_id: Some(device_id.trim().to_string()),
        })
        .await;
    }
}

async fn ensure_device_registered(settings: &CompanySetting) -> EnsureDeviceResult {
    let configured_id = settings
        .wa_device_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let Some(list_url) = endpoint(settings, "/devices") else {
        return EnsureDeviceResult {
            ok: false,
            not_found: false,
            device_id: configured_id,
            devices: Vec::new(),
            error: Some("Go-WhatsApp Base URL is not configured.".to_string()),
        };
    };

    let list_res = match apply_auth(client::get(&list_url).accept_json(), settings, Some(None)).await
    {
        Ok(res) => res,
        Err(_) => {
            return EnsureDeviceResult {
                ok: false,
                not_found: false,
                device_id: configured_id,
                devices: Vec::new(),
                error: Some("Unable to reach Go-WhatsApp gateway.".to_string()),
            };
        }
    };

    if list_res.status().as_u16() == 404 {
        return EnsureDeviceResult {
            ok: true,
            not_found: true,
            device_id: configured_id,
            devices: Vec::new(),
            error: None,
        };
    }

    if !list_res.successful() {
        return EnsureDeviceResult {
            ok: false,
            not_found: false,
            device_id: configured_id,
            devices: Vec::new(),
            error: Some(format_gowa_error(
                "Go-WhatsApp gateway returned error",
                &list_res,
            )),
        };
    }

    let list_json = list_res.json::<Value>().unwrap_or(Value::Null);
    let mut devices = list_json["results"]
        .as_array()
        .map(|arr| normalize_devices(arr))
        .unwrap_or_default();

    if let Some(ref target) = configured_id
        && devices.iter().any(|d| d.id == *target)
    {
        return EnsureDeviceResult {
            ok: true,
            not_found: false,
            device_id: Some(target.clone()),
            devices,
            error: None,
        };
    }

    if configured_id.is_none()
        && let Some(first) = devices.first()
    {
        let first_id = first.id.clone();
        persist_resolved_device_id(settings, &first_id).await;
        return EnsureDeviceResult {
            ok: true,
            not_found: false,
            device_id: Some(first_id),
            devices,
            error: None,
        };
    }

    let target_id = configured_id
        .clone()
        .unwrap_or_else(|| DEFAULT_DEVICE_ID.to_string());

    let create_res = match apply_auth(
        client::post(&list_url).accept_json(),
        settings,
        Some(None),
    )
    .json(json!({ "device_id": target_id }))
    .await
    {
        Ok(res) => res,
        Err(_) => {
            return EnsureDeviceResult {
                ok: false,
                not_found: false,
                device_id: Some(target_id),
                devices,
                error: Some("Unable to reach Go-WhatsApp gateway.".to_string()),
            };
        }
    };

    if create_res.successful() || create_res.status().as_u16() == 409 {
        if let Ok(refreshed) =
            apply_auth(client::get(&list_url).accept_json(), settings, Some(None)).await
            && refreshed.successful()
        {
            let refreshed_json = refreshed.json::<Value>().unwrap_or(Value::Null);
            if let Some(arr) = refreshed_json["results"].as_array() {
                devices = normalize_devices(arr);
            }
        }

        if !devices.iter().any(|d| d.id == target_id) {
            devices.push(GowaDevice {
                id: target_id.clone(),
                name: target_id.clone(),
                status: "disconnected".to_string(),
            });
        }

        persist_resolved_device_id(settings, &target_id).await;

        return EnsureDeviceResult {
            ok: true,
            not_found: false,
            device_id: Some(target_id),
            devices,
            error: None,
        };
    }

    EnsureDeviceResult {
        ok: false,
        not_found: false,
        device_id: Some(target_id),
        devices,
        error: Some(format_gowa_error(
            "Failed to create Go-WhatsApp device slot",
            &create_res,
        )),
    }
}

pub async fn send_message(phone: &str, message: &str) -> (bool, String) {
    let Ok(settings) = CompanySetting::current().await else {
        return (false, "Unable to load company settings.".to_string());
    };
    let Some(url) = endpoint(&settings, "/send/message") else {
        return (false, "Go-WhatsApp Base URL is not configured.".to_string());
    };

    let normalized = billing::normalize_whatsapp_phone(phone);
    let target = if normalized.is_empty() {
        phone.to_string()
    } else {
        normalized
    };

    let payload = json!({ "phone": target, "message": message });
    let first = apply_auth(client::post(&url), &settings, None)
        .json(payload.clone())
        .await;

    let res = match first {
        Ok(res) if is_device_lookup_error(res.status().as_u16()) => {
            let ensured = ensure_device_registered(&settings).await;
            if ensured.ok && !ensured.not_found {
                match apply_auth(
                    client::post(&url),
                    &settings,
                    Some(ensured.device_id.as_deref()),
                )
                .json(payload)
                .await
                {
                    Ok(retry) => retry,
                    Err(e) => return (false, format!("GOWA connection error: {e}")),
                }
            } else {
                res
            }
        }
        Ok(res) => res,
        Err(e) => return (false, format!("GOWA connection error: {e}")),
    };

    (
        res.successful(),
        format!("HTTP {}: {}", res.status().as_u16(), res.text()),
    )
}

pub async fn get_devices() -> GowaStatus {
    let Ok(settings) = CompanySetting::current().await else {
        return GowaStatus {
            ok: false,
            devices: Vec::new(),
            error: Some("Unable to load company settings.".to_string()),
        };
    };
    let Some(url) = endpoint(&settings, "/app/devices") else {
        return GowaStatus {
            ok: false,
            devices: Vec::new(),
            error: Some("Go-WhatsApp Base URL is not configured.".to_string()),
        };
    };

    let req = apply_auth(client::get(&url).accept_json(), &settings, None);
    match req.await {
        Ok(res) if res.successful() => {
            let json = res.json::<Value>().unwrap_or(Value::Null);
            let list = json["results"]
                .as_array()
                .map(|arr| normalize_devices(arr))
                .unwrap_or_default();
            GowaStatus {
                ok: true,
                devices: list,
                error: None,
            }
        }
        Ok(res) if is_device_lookup_error(res.status().as_u16()) => {
            let ensured = ensure_device_registered(&settings).await;
            if ensured.ok && !ensured.not_found {
                return GowaStatus {
                    ok: true,
                    devices: ensured.devices,
                    error: None,
                };
            }
            GowaStatus {
                ok: false,
                devices: Vec::new(),
                error: Some(
                    ensured
                        .error
                        .unwrap_or_else(|| format_gowa_error("Go-WhatsApp gateway error", &res)),
                ),
            }
        }
        Ok(res) => GowaStatus {
            ok: false,
            devices: Vec::new(),
            error: Some(format_gowa_error("Go-WhatsApp gateway error", &res)),
        },
        Err(_) => GowaStatus {
            ok: false,
            devices: Vec::new(),
            error: Some("Unable to reach Go-WhatsApp gateway.".to_string()),
        },
    }
}

async fn parse_login_qr_response(
    settings: &CompanySetting,
    res: &client::Response,
    active_device_id: Option<&str>,
) -> QrLoginResult {
    if let Some(mime) = allowed_qr_mime(res.header("content-type")) {
        let bytes = res.bytes();
        if bytes.is_empty() || bytes.len() > MAX_QR_IMAGE_BYTES {
            return QrLoginResult {
                ok: false,
                qr_data_uri: None,
                qr_link: None,
                duration: Some(30),
                device_id: active_device_id.map(str::to_string),
                message: "QR code image size is invalid.".to_string(),
            };
        }
        let data_uri = format!("data:{mime};base64,{}", BASE64.encode(bytes));
        return QrLoginResult {
            ok: true,
            qr_data_uri: Some(data_uri),
            qr_link: None,
            duration: Some(30),
            device_id: active_device_id.map(str::to_string),
            message: "Please scan this QR code using the WhatsApp mobile app.".to_string(),
        };
    }

    let json = res.json::<Value>().unwrap_or(Value::Null);
    let qr_link = json["results"]["qr_link"]
        .as_str()
        .or_else(|| json["results"]["qr_code"].as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let duration = json["results"]["qr_duration"].as_u64().or(Some(30));
    let device_id = json["results"]["device_id"]
        .as_str()
        .map(str::to_string)
        .or_else(|| active_device_id.map(str::to_string));
    let message = json["message"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Please scan this QR code using the WhatsApp mobile app.")
        .to_string();

    if let Some(ref link) = qr_link {
        let looks_like_url =
            link.starts_with("http://") || link.starts_with("https://") || link.starts_with('/');

        if looks_like_url {
            if let Some(resolved_url) = resolve_asset_url(settings, link)
                && let Ok(img_res) =
                    apply_auth(client::get(&resolved_url), settings, Some(active_device_id)).await
                && img_res.successful()
                && let Some(mime) = allowed_qr_mime(img_res.header("content-type"))
            {
                let bytes = img_res.bytes();
                if !bytes.is_empty() && bytes.len() <= MAX_QR_IMAGE_BYTES {
                    let data_uri = format!("data:{mime};base64,{}", BASE64.encode(bytes));
                    return QrLoginResult {
                        ok: true,
                        qr_data_uri: Some(data_uri),
                        qr_link: Some(link.clone()),
                        duration,
                        device_id,
                        message,
                    };
                }
            }

            return QrLoginResult {
                ok: false,
                qr_data_uri: None,
                qr_link: Some(link.clone()),
                duration,
                device_id,
                message: "Unable to load QR code image from the Go-WhatsApp server.".to_string(),
            };
        }

        return QrLoginResult {
            ok: true,
            qr_data_uri: None,
            qr_link: Some(link.clone()),
            duration,
            device_id,
            message,
        };
    }

    QrLoginResult {
        ok: false,
        qr_data_uri: None,
        qr_link: None,
        duration,
        device_id,
        message: if message.is_empty() {
            "Go-WhatsApp did not return a QR code.".to_string()
        } else {
            message
        },
    }
}

pub async fn request_qr_login() -> QrLoginResult {
    let Ok(settings) = CompanySetting::current().await else {
        return QrLoginResult {
            ok: false,
            qr_data_uri: None,
            qr_link: None,
            duration: None,
            device_id: None,
            message: "Unable to load company settings.".to_string(),
        };
    };
    let Some(url) = endpoint(&settings, "/app/login") else {
        return QrLoginResult {
            ok: false,
            qr_data_uri: None,
            qr_link: None,
            duration: None,
            device_id: None,
            message: "Go-WhatsApp Base URL is not configured.".to_string(),
        };
    };

    let mut active_device_id = settings
        .wa_device_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let first = apply_auth(client::get(&url).accept_json(), &settings, None).await;
    let res = match first {
        Ok(res) if is_device_lookup_error(res.status().as_u16()) => {
            let ensured = ensure_device_registered(&settings).await;
            if !ensured.ok || ensured.not_found {
                return QrLoginResult {
                    ok: false,
                    qr_data_uri: None,
                    qr_link: None,
                    duration: None,
                    device_id: active_device_id,
                    message: ensured
                        .error
                        .unwrap_or_else(|| format_gowa_error("GOWA login failed", &res)),
                };
            }
            active_device_id = ensured.device_id.or(active_device_id);
            let retry = match apply_auth(
                client::get(&url).accept_json(),
                &settings,
                Some(active_device_id.as_deref()),
            )
            .await
            {
                Ok(r) => r,
                Err(_) => {
                    return QrLoginResult {
                        ok: false,
                        qr_data_uri: None,
                        qr_link: None,
                        duration: None,
                        device_id: active_device_id,
                        message: "Unable to reach Go-WhatsApp gateway.".to_string(),
                    };
                }
            };

            if retry.status().as_u16() == 404
                && let Some(ref dev) = active_device_id
                && let Some(v8_url) = endpoint(&settings, &format!("/devices/{dev}/login"))
            {
                match apply_auth(
                    client::get(&v8_url).accept_json(),
                    &settings,
                    Some(Some(dev.as_str())),
                )
                .await
                {
                    Ok(r) => r,
                    Err(_) => {
                        return QrLoginResult {
                            ok: false,
                            qr_data_uri: None,
                            qr_link: None,
                            duration: None,
                            device_id: active_device_id,
                            message: "Unable to reach Go-WhatsApp gateway.".to_string(),
                        };
                    }
                }
            } else {
                retry
            }
        }
        Ok(res) => res,
        Err(_) => {
            return QrLoginResult {
                ok: false,
                qr_data_uri: None,
                qr_link: None,
                duration: None,
                device_id: active_device_id,
                message: "Unable to reach Go-WhatsApp gateway.".to_string(),
            };
        }
    };

    if !res.successful() {
        return QrLoginResult {
            ok: false,
            qr_data_uri: None,
            qr_link: None,
            duration: None,
            device_id: active_device_id,
            message: format_gowa_error("GOWA login failed", &res),
        };
    }

    parse_login_qr_response(&settings, &res, active_device_id.as_deref()).await
}

pub async fn login_with_code(phone: &str) -> (bool, Option<String>, String) {
    let Ok(settings) = CompanySetting::current().await else {
        return (false, None, "Unable to load company settings.".to_string());
    };
    let Some(url) = endpoint(&settings, "/app/login-with-code") else {
        return (
            false,
            None,
            "Go-WhatsApp Base URL is not configured.".to_string(),
        );
    };
    let normalized = billing::normalize_whatsapp_phone(phone);
    let target = if normalized.is_empty() {
        phone.trim().to_string()
    } else {
        normalized
    };

    let first = apply_auth(
        client::get(&url)
            .accept_json()
            .query([("phone", target.as_str())]),
        &settings,
        None,
    )
    .await;

    let res = match first {
        Ok(res) if is_device_lookup_error(res.status().as_u16()) => {
            let ensured = ensure_device_registered(&settings).await;
            if !ensured.ok || ensured.not_found {
                return (
                    false,
                    None,
                    ensured
                        .error
                        .unwrap_or_else(|| format_gowa_error("GOWA pairing failed", &res)),
                );
            }
            let dev = ensured.device_id;
            let retry = match apply_auth(
                client::get(&url)
                    .accept_json()
                    .query([("phone", target.as_str())]),
                &settings,
                Some(dev.as_deref()),
            )
            .await
            {
                Ok(r) => r,
                Err(_) => return (false, None, "Unable to reach Go-WhatsApp gateway.".to_string()),
            };

            if retry.status().as_u16() == 404
                && let Some(ref dev_id) = dev
                && let Some(v8_url) = endpoint(&settings, &format!("/devices/{dev_id}/login/code"))
            {
                match apply_auth(
                    client::post(&v8_url).accept_json(),
                    &settings,
                    Some(Some(dev_id.as_str())),
                )
                .json(json!({ "phone": target }))
                .await
                {
                    Ok(r) => r,
                    Err(_) => {
                        return (false, None, "Unable to reach Go-WhatsApp gateway.".to_string());
                    }
                }
            } else {
                retry
            }
        }
        Ok(res) => res,
        Err(_) => return (false, None, "Unable to reach Go-WhatsApp gateway.".to_string()),
    };

    if res.successful() {
        let json = res.json::<Value>().unwrap_or(Value::Null);
        let code = json["results"]["pair_code"]
            .as_str()
            .or_else(|| json["results"]["code"].as_str())
            .map(str::to_string);
        let msg = json["message"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Pairing code generated.")
            .to_string();
        (true, code, msg)
    } else {
        (false, None, format_gowa_error("GOWA pairing failed", &res))
    }
}

async fn device_action(legacy_path: &str, v8_action: &str, success_msg: &str) -> (bool, String) {
    let Ok(settings) = CompanySetting::current().await else {
        return (false, "Unable to load company settings.".to_string());
    };
    let Some(url) = endpoint(&settings, legacy_path) else {
        return (false, "Go-WhatsApp Base URL is not configured.".to_string());
    };

    let first = apply_auth(client::get(&url).accept_json(), &settings, None).await;
    let res = match first {
        Ok(res) if is_device_lookup_error(res.status().as_u16()) => {
            let ensured = ensure_device_registered(&settings).await;
            if !ensured.ok || ensured.not_found {
                return (
                    false,
                    ensured
                        .error
                        .unwrap_or_else(|| format_gowa_error("GOWA action failed", &res)),
                );
            }
            let dev = ensured.device_id;
            let retry = match apply_auth(
                client::get(&url).accept_json(),
                &settings,
                Some(dev.as_deref()),
            )
            .await
            {
                Ok(r) => r,
                Err(_) => return (false, "Unable to reach Go-WhatsApp gateway.".to_string()),
            };

            if retry.status().as_u16() == 404
                && let Some(ref dev_id) = dev
                && let Some(v8_url) = endpoint(&settings, &format!("/devices/{dev_id}/{v8_action}"))
            {
                match apply_auth(
                    client::post(&v8_url).accept_json(),
                    &settings,
                    Some(Some(dev_id.as_str())),
                )
                .await
                {
                    Ok(r) => r,
                    Err(_) => return (false, "Unable to reach Go-WhatsApp gateway.".to_string()),
                }
            } else {
                retry
            }
        }
        Ok(res) => res,
        Err(_) => return (false, "Unable to reach Go-WhatsApp gateway.".to_string()),
    };

    if res.successful() {
        (true, success_msg.to_string())
    } else {
        (false, format_gowa_error("GOWA action failed", &res))
    }
}

pub async fn reconnect_device() -> (bool, String) {
    device_action(
        "/app/reconnect",
        "reconnect",
        "WhatsApp device reconnect requested.",
    )
    .await
}

pub async fn logout_device() -> (bool, String) {
    device_action("/app/logout", "logout", "WhatsApp device logged out.").await
}

fn format_rupiah(raw: &str) -> String {
    let int_part = raw.split('.').next().unwrap_or("0").trim();
    let (sign, digits) = match int_part.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", int_part),
    };
    let mut out = String::with_capacity(digits.len() + digits.len() / 3 + 4);
    for (idx, ch) in digits.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    let formatted: String = out.chars().rev().collect();
    format!("Rp {sign}{formatted}")
}

pub fn render_template(body: &str, vars: &[(&str, &str)]) -> String {
    let mut rendered = body.to_string();
    for (k, v) in vars {
        rendered = rendered.replace(&format!("{{{k}}}"), v);
    }
    rendered
}

pub async fn send_template_notification(
    customer: &Customer,
    template_key: &str,
    invoice: Option<&Invoice>,
) -> laravel::Result<bool> {
    let settings = CompanySetting::current().await?;
    let template = NotificationTemplate::query()
        .filter(NotificationTemplate::key.eq(template_key))
        .first()
        .await?;

    let template = match template {
        Some(t) => Some(t),
        None => {
            let alias = match template_key {
                "invoice_reminder_h3" => Some("reminder_h3"),
                _ => None,
            };
            match alias {
                Some(alt) => {
                    NotificationTemplate::query()
                        .filter(NotificationTemplate::key.eq(alt))
                        .first()
                        .await?
                }
                None => None,
            }
        }
    };

    let raw_body = match template {
        Some(t) if !t.is_active => return Ok(false),
        Some(t) => t.body_template,
        None => NotificationTemplate::defaults()
            .iter()
            .find(|d| d.key == template_key)
            .map(|d| d.body_template.to_string())
            .unwrap_or_else(|| match template_key {
                "invoice_reminder_h3" => NotificationTemplate::defaults()
                    .iter()
                    .find(|d| d.key == "reminder_h3")
                    .map(|d| d.body_template.to_string())
                    .unwrap_or_default(),
                "invoice_due_today" => "[{company_name}] Halo {customer_name}, tagihan internet paket {package} ({no_invoice}) sebesar {amount} JATUH TEMPO HARI INI ({due_date}). Segera lakukan pembayaran via QRIS agar layanan tetap aktif: {payment_link}".to_string(),
                "invoice_overdue" => "[{company_name}] PERHATIAN {customer_name}, tagihan internet paket {package} ({no_invoice}) sebesar {amount} telah melewati jatuh tempo ({due_date}). Segera lunasi agar layanan tidak terisolir: {payment_link}".to_string(),
                _ => "[{company_name}] Pemberitahuan untuk {customer_name}.".to_string(),
            }),
    };

    let sub = match invoice {
        Some(inv) => Subscription::find(inv.subscription_id).await?,
        None => None,
    };
    let sub = match sub {
        Some(s) => Some(s),
        None => {
            Subscription::query()
                .filter(Subscription::customer_id.eq(customer.id))
                .order_by(Subscription::id.desc())
                .first()
                .await?
        }
    };
    let pkg_name = match &sub {
        Some(s) => Package::find(s.package_id)
            .await?
            .map(|p| p.name)
            .unwrap_or_else(|| "Internet".to_string()),
        None => "Internet".to_string(),
    };

    let app_url = laravel::config().app.url.trim_end_matches('/').to_string();
    let payment_link = invoice
        .map(|inv| format!("{app_url}/bayar/{}", inv.public_token))
        .unwrap_or_default();
    let amount = invoice
        .map(|inv| format_rupiah(&inv.total_amount.to_string()))
        .unwrap_or_default();
    let due_date = invoice
        .map(|inv| inv.due_date.to_string())
        .unwrap_or_default();
    let inv_num = invoice
        .map(|inv| inv.invoice_number.clone())
        .unwrap_or_default();
    let pppoe = sub
        .as_ref()
        .map(|s| s.service_username.clone())
        .unwrap_or_default();
    let isolir_date = billing::today_jakarta().to_string();

    let message = render_template(
        &raw_body,
        &[
            ("company_name", &settings.company_name),
            ("customer_name", &customer.full_name),
            ("package", &pkg_name),
            ("no_invoice", &inv_num),
            ("invoice_number", &inv_num),
            ("amount", &amount),
            ("due_date", &due_date),
            ("payment_link", &payment_link),
            ("pppoe_username", &pppoe),
            ("isolir_date", &isolir_date),
        ],
    );

    let (ok, resp) = send_message(&customer.phone_whatsapp, &message).await;

    create!(WhatsappNotificationLog {
        customer_id: customer.id,
        invoice_id: invoice.map(|i| i.id),
        broadcast_id: None::<i64>,
        template_type: template_key,
        recipient_phone: customer.phone_whatsapp.as_str(),
        message_body: message,
        delivery_status: if ok { "sent" } else { "failed" },
        gateway_response: Some(resp),
        created_at: Some(laravel::now()),
    })
    .await?;

    Ok(ok)
}

pub struct BroadcastOptions<'a> {
    pub title: Option<&'a str>,
    pub target_segment: &'a str,
    pub message_body: &'a str,
    pub customer_ids: &'a [i64],
    pub router_id: Option<i64>,
    pub package_id: Option<i64>,
}

pub async fn run_broadcast_with_options(
    actor: &User,
    opts: BroadcastOptions<'_>,
) -> laravel::Result<WhatsappBroadcast> {
    let settings = CompanySetting::current().await?;
    let all_customers = Customer::query()
        .order_by(Customer::id.asc())
        .get()
        .await?;
    let subs = Subscription::all().await?;
    let packages: HashMap<i64, String> = Package::all()
        .await?
        .into_iter()
        .map(|p| (p.id, p.name))
        .collect();
    let unpaid_customer_ids: std::collections::HashSet<i64> = Invoice::query()
        .filter(
            Invoice::status.eq(InvoiceStatus::Unpaid) | Invoice::status.eq(InvoiceStatus::Overdue),
        )
        .get()
        .await?
        .into_iter()
        .map(|i| i.customer_id)
        .collect();

    let mut subs_by_customer: HashMap<i64, Vec<&Subscription>> = HashMap::new();
    for s in &subs {
        subs_by_customer.entry(s.customer_id).or_default().push(s);
    }

    let recipients: Vec<Customer> = all_customers
        .into_iter()
        .filter(|c| {
            let csubs = subs_by_customer.get(&c.id);
            if let Some(rid) = opts.router_id
                && !csubs.is_some_and(|v| v.iter().any(|s| s.mikrotik_router_id == rid))
            {
                return false;
            }
            if let Some(pid) = opts.package_id
                && !csubs.is_some_and(|v| v.iter().any(|s| s.package_id == pid))
            {
                return false;
            }
            match opts.target_segment {
                "manual" => opts.customer_ids.contains(&c.id),
                "active" => csubs
                    .is_some_and(|v| v.iter().any(|s| s.status == SubscriptionStatus::Active)),
                "isolated" => csubs
                    .is_some_and(|v| v.iter().any(|s| s.status == SubscriptionStatus::Isolated)),
                "pending_installation" => csubs.is_some_and(|v| {
                    v.iter()
                        .any(|s| s.status == SubscriptionStatus::PendingInstallation)
                }),
                "suspended" => csubs
                    .is_some_and(|v| v.iter().any(|s| s.status == SubscriptionStatus::Suspended)),
                "unpaid_invoice" => unpaid_customer_ids.contains(&c.id),
                _ => true,
            }
        })
        .collect();

    let now = laravel::now().timestamp();
    let mut broadcast = create!(WhatsappBroadcast {
        created_by: Some(actor.id),
        title: opts
            .title
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string),
        target_segment: opts.target_segment,
        segment_filters: Some(json!({
            "router_id": opts.router_id,
            "package_id": opts.package_id,
            "manual_count": opts.customer_ids.len(),
        })),
        template_key: None::<String>,
        message_body: opts.message_body,
        dispatch_mode: "sync",
        delay_seconds: 0,
        total_recipients: recipients.len() as i32,
        sent_count: 0,
        failed_count: 0,
        status: "sending",
        started_at: Some(now),
        completed_at: None::<Timestamp>,
    })
    .await?;

    let mut sent = 0i32;
    let mut failed = 0i32;

    for customer in recipients {
        let primary_sub = subs_by_customer.get(&customer.id).and_then(|v| v.first());
        let pkg_name = primary_sub
            .and_then(|s| packages.get(&s.package_id))
            .map(String::as_str)
            .unwrap_or("Internet");
        let pppoe = primary_sub
            .map(|s| s.service_username.as_str())
            .unwrap_or("-");

        let rendered = render_template(
            opts.message_body,
            &[
                ("company_name", &settings.company_name),
                ("customer_name", &customer.full_name),
                ("customer_code", &customer.customer_code),
                ("package", pkg_name),
                ("pppoe_username", pppoe),
            ],
        );
        let (ok, resp) = send_message(&customer.phone_whatsapp, &rendered).await;
        if ok {
            sent += 1;
        } else {
            failed += 1;
        }

        let _ = create!(WhatsappNotificationLog {
            customer_id: customer.id,
            invoice_id: None::<i64>,
            broadcast_id: Some(broadcast.id),
            template_type: "broadcast",
            recipient_phone: customer.phone_whatsapp.as_str(),
            message_body: rendered,
            delivery_status: if ok { "sent" } else { "failed" },
            gateway_response: Some(resp),
            created_at: Some(laravel::now()),
        })
        .await;
    }

    let final_status = if failed == 0 {
        "completed"
    } else if sent > 0 {
        "completed_with_errors"
    } else {
        "failed"
    };

    update!(broadcast {
        sent_count: sent,
        failed_count: failed,
        status: final_status,
        completed_at: Some(laravel::now()),
    })
    .await?;

    Ok(broadcast)
}

pub async fn run_broadcast(
    actor: &User,
    title: Option<&str>,
    target_segment: &str,
    message_body: &str,
) -> laravel::Result<WhatsappBroadcast> {
    run_broadcast_with_options(
        actor,
        BroadcastOptions {
            title,
            target_segment,
            message_body,
            customer_ids: &[],
            router_id: None,
            package_id: None,
        },
    )
    .await
}
