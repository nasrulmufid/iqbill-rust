use std::collections::HashMap;

use laravel::http::client;
use laravel::model::{create, update};
use serde::Serialize;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::actions::billing;
use crate::models::{
    Customer, MikrotikBackup, MikrotikProvisioningLog, MikrotikRouter, Package, PppoeUsageLog,
    Subscription, SubscriptionStatus, User,
};

#[derive(Debug, Clone, Serialize)]
pub struct PppoeSecretInfo {
    pub id: String,
    pub name: String,
    pub profile: String,
    pub remote_address: String,
    pub disabled: bool,
    pub comment: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct PppoeActiveSession {
    pub id: String,
    pub name: String,
    pub address: String,
    pub uptime: String,
    pub caller_id: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct PppoeProfileInfo {
    pub id: String,
    pub name: String,
    pub local_address: String,
    pub remote_address: String,
    pub rate_limit: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct TrafficSample {
    pub interface: String,
    pub rx_bps: u64,
    pub tx_bps: u64,
    pub rx_mbps: f64,
    pub tx_mbps: f64,
}

fn rest_base_url(router: &MikrotikRouter) -> String {
    let scheme = if router.use_ssl { "https" } else { "http" };
    format!("{scheme}://{}:{}/rest", router.host.trim(), router.rest_port)
}

async fn ros7_get(router: &MikrotikRouter, path: &str) -> Result<Value, String> {
    let url = format!("{}{path}", rest_base_url(router));
    let res = client::get(&url)
        .accept_json()
        .basic_auth(&router.username, router.password_encrypted.as_str())
        .await
        .map_err(|e| format!("RouterOS REST connection failed: {e}"))?;

    if !res.successful() {
        return Err(format!(
            "RouterOS REST HTTP {}: {}",
            res.status().as_u16(),
            res.text()
        ));
    }
    res.json::<Value>()
        .map_err(|e| format!("Invalid RouterOS REST JSON: {e}"))
}

async fn ros7_post(router: &MikrotikRouter, path: &str, body: Value) -> Result<Value, String> {
    let url = format!("{}{path}", rest_base_url(router));
    let res = client::post(&url)
        .accept_json()
        .basic_auth(&router.username, router.password_encrypted.as_str())
        .json(body)
        .await
        .map_err(|e| format!("RouterOS REST connection failed: {e}"))?;

    if !res.successful() {
        return Err(format!(
            "RouterOS REST HTTP {}: {}",
            res.status().as_u16(),
            res.text()
        ));
    }
    Ok(res.json::<Value>().unwrap_or(Value::Null))
}

async fn ros7_patch(router: &MikrotikRouter, path: &str, body: Value) -> Result<Value, String> {
    let url = format!("{}{path}", rest_base_url(router));
    let res = client::patch(&url)
        .accept_json()
        .basic_auth(&router.username, router.password_encrypted.as_str())
        .json(body)
        .await
        .map_err(|e| format!("RouterOS REST connection failed: {e}"))?;

    if !res.successful() {
        return Err(format!(
            "RouterOS REST HTTP {}: {}",
            res.status().as_u16(),
            res.text()
        ));
    }
    Ok(res.json::<Value>().unwrap_or(Value::Null))
}

async fn ros7_delete(router: &MikrotikRouter, path: &str) -> Result<(), String> {
    let url = format!("{}{path}", rest_base_url(router));
    let res = client::delete(&url)
        .accept_json()
        .basic_auth(&router.username, router.password_encrypted.as_str())
        .await
        .map_err(|e| format!("RouterOS REST connection failed: {e}"))?;

    if !res.successful() {
        return Err(format!(
            "RouterOS REST HTTP {}: {}",
            res.status().as_u16(),
            res.text()
        ));
    }
    Ok(())
}

/// Minimal RouterOS v6 Binary API client over TCP (length-prefixed word framing).
async fn ros6_command(
    router: &MikrotikRouter,
    words: &[&str],
) -> Result<Vec<HashMap<String, String>>, String> {
    let addr = format!("{}:{}", router.host.trim(), router.api_port);
    let mut stream = tokio::time::timeout(
        std::time::Duration::from_secs(6),
        TcpStream::connect(&addr),
    )
    .await
    .map_err(|_| format!("RouterOS v6 TCP connect timeout ({addr})"))?
    .map_err(|e| format!("RouterOS v6 TCP connect failed ({addr}): {e}"))?;

    // Authenticate with RouterOS 6.43+ cleartext /login
    let user_attr = format!("=name={}", router.username);
    let pass_attr = format!("=password={}", router.password_encrypted.as_str());
    write_ros6_sentence(&mut stream, &["/login", &user_attr, &pass_attr]).await?;
    let _login_resp = read_ros6_reply(&mut stream).await?;

    write_ros6_sentence(&mut stream, words).await?;
    read_ros6_reply(&mut stream).await
}

async fn write_ros6_sentence(stream: &mut TcpStream, words: &[&str]) -> Result<(), String> {
    for word in words {
        let bytes = word.as_bytes();
        write_ros6_len(stream, bytes.len()).await?;
        stream
            .write_all(bytes)
            .await
            .map_err(|e| format!("ROS6 write error: {e}"))?;
    }
    stream
        .write_all(&[0u8])
        .await
        .map_err(|e| format!("ROS6 flush error: {e}"))
}

async fn write_ros6_len(stream: &mut TcpStream, len: usize) -> Result<(), String> {
    let buf: Vec<u8> = if len < 0x80 {
        vec![len as u8]
    } else if len < 0x4000 {
        let v = len | 0x8000;
        vec![(v >> 8) as u8, (v & 0xFF) as u8]
    } else if len < 0x200000 {
        let v = len | 0xC00000;
        vec![(v >> 16) as u8, ((v >> 8) & 0xFF) as u8, (v & 0xFF) as u8]
    } else {
        let v = len | 0xE0000000;
        vec![
            (v >> 24) as u8,
            ((v >> 16) & 0xFF) as u8,
            ((v >> 8) & 0xFF) as u8,
            (v & 0xFF) as u8,
        ]
    };
    stream
        .write_all(&buf)
        .await
        .map_err(|e| format!("ROS6 length write error: {e}"))
}

async fn read_ros6_word(stream: &mut TcpStream) -> Result<String, String> {
    let mut b0 = [0u8; 1];
    stream
        .read_exact(&mut b0)
        .await
        .map_err(|e| format!("ROS6 read error: {e}"))?;
    let c = b0[0] as usize;
    let len = if c < 0x80 {
        c
    } else if (c & 0xC0) == 0x80 {
        let mut b1 = [0u8; 1];
        stream
            .read_exact(&mut b1)
            .await
            .map_err(|e| format!("ROS6 read error: {e}"))?;
        ((c & !0xC0) << 8) | (b1[0] as usize)
    } else {
        let mut rest = [0u8; 2];
        stream
            .read_exact(&mut rest)
            .await
            .map_err(|e| format!("ROS6 read error: {e}"))?;
        ((c & !0xE0) << 16) | ((rest[0] as usize) << 8) | (rest[1] as usize)
    };
    if len == 0 {
        return Ok(String::new());
    }
    let mut buf = vec![0u8; len];
    stream
        .read_exact(&mut buf)
        .await
        .map_err(|e| format!("ROS6 word read error: {e}"))?;
    Ok(String::from_utf8_lossy(&buf).to_string())
}

async fn read_ros6_reply(stream: &mut TcpStream) -> Result<Vec<HashMap<String, String>>, String> {
    let mut rows = Vec::new();
    loop {
        let mut sentence = Vec::new();
        loop {
            let word = read_ros6_word(stream).await?;
            if word.is_empty() {
                break;
            }
            sentence.push(word);
        }
        if sentence.is_empty() {
            continue;
        }
        match sentence[0].as_str() {
            "!done" => return Ok(rows),
            "!trap" | "!fatal" => {
                let msg = sentence
                    .iter()
                    .find_map(|w| w.strip_prefix("=message="))
                    .unwrap_or("RouterOS API error");
                return Err(msg.to_string());
            }
            "!re" => {
                let mut map = HashMap::new();
                for w in sentence.iter().skip(1) {
                    if let Some(rest) = w.strip_prefix('=')
                        && let Some((k, v)) = rest.split_once('=')
                    {
                        map.insert(k.to_string(), v.to_string());
                    }
                }
                rows.push(map);
            }
            _ => {}
        }
    }
}

pub async fn test_connection(router: &mut MikrotikRouter) -> laravel::Result<(bool, String)> {
    let now = laravel::now().timestamp();
    let result = if router.ros_version_type == "v6" {
        ros6_command(router, &["/system/resource/print"]).await.map(|rows| {
            rows.first()
                .and_then(|r| r.get("version"))
                .cloned()
                .unwrap_or_else(|| "v6".to_string())
        })
    } else {
        ros7_get(router, "/system/resource").await.map(|val| {
            val["version"]
                .as_str()
                .unwrap_or("v7")
                .to_string()
        })
    };

    match result {
        Ok(version) => {
            update!((*router) {
                is_reachable: true,
                ros_version: Some(version.clone()),
                last_health_check_at: Some(now),
                last_health_error: None::<String>,
            })
            .await?;
            Ok((
                true,
                format!("Connected to {} (RouterOS {version}).", router.name),
            ))
        }
        Err(err) => {
            update!((*router) {
                is_reachable: false,
                last_health_check_at: Some(now),
                last_health_error: Some(err.clone()),
            })
            .await?;
            Ok((false, format!("Connection to {} failed: {err}", router.name)))
        }
    }
}

pub async fn list_pppoe(
    router: &MikrotikRouter,
) -> Result<(Vec<PppoeActiveSession>, Vec<PppoeSecretInfo>), String> {
    if router.ros_version_type == "v6" {
        let active_rows = ros6_command(router, &["/ppp/active/print"]).await?;
        let secret_rows = ros6_command(router, &["/ppp/secret/print"]).await?;
        let active = active_rows
            .into_iter()
            .map(|r| PppoeActiveSession {
                id: r.get(".id").cloned().unwrap_or_default(),
                name: r.get("name").cloned().unwrap_or_default(),
                address: r.get("address").cloned().unwrap_or_default(),
                uptime: r.get("uptime").cloned().unwrap_or_default(),
                caller_id: r.get("caller-id").cloned().unwrap_or_default(),
            })
            .collect();
        let secrets = secret_rows
            .into_iter()
            .map(|r| PppoeSecretInfo {
                id: r.get(".id").cloned().unwrap_or_default(),
                name: r.get("name").cloned().unwrap_or_default(),
                profile: r.get("profile").cloned().unwrap_or_default(),
                remote_address: r.get("remote-address").cloned().unwrap_or_default(),
                disabled: r.get("disabled").is_some_and(|v| v == "true"),
                comment: r.get("comment").cloned().unwrap_or_default(),
            })
            .collect();
        return Ok((active, secrets));
    }

    let active_json = ros7_get(router, "/ppp/active").await?;
    let secret_json = ros7_get(router, "/ppp/secret").await?;

    let active = active_json
        .as_array()
        .map(|arr| {
            arr.iter()
                .map(|r| PppoeActiveSession {
                    id: r[".id"].as_str().unwrap_or("").to_string(),
                    name: r["name"].as_str().unwrap_or("").to_string(),
                    address: r["address"].as_str().unwrap_or("").to_string(),
                    uptime: r["uptime"].as_str().unwrap_or("").to_string(),
                    caller_id: r["caller-id"].as_str().unwrap_or("").to_string(),
                })
                .collect()
        })
        .unwrap_or_default();

    let secrets = secret_json
        .as_array()
        .map(|arr| {
            arr.iter()
                .map(|r| PppoeSecretInfo {
                    id: r[".id"].as_str().unwrap_or("").to_string(),
                    name: r["name"].as_str().unwrap_or("").to_string(),
                    profile: r["profile"].as_str().unwrap_or("").to_string(),
                    remote_address: r["remote-address"].as_str().unwrap_or("").to_string(),
                    disabled: r["disabled"].as_str().is_some_and(|v| v == "true")
                        || r["disabled"].as_bool().unwrap_or(false),
                    comment: r["comment"].as_str().unwrap_or("").to_string(),
                })
                .collect()
        })
        .unwrap_or_default();

    Ok((active, secrets))
}

pub async fn disconnect_session(router: &MikrotikRouter, session_id: &str) -> Result<(), String> {
    if router.ros_version_type == "v6" {
        let id_arg = format!("=.id={session_id}");
        let _ = ros6_command(router, &["/ppp/active/remove", &id_arg]).await?;
        return Ok(());
    }
    ros7_delete(router, &format!("/ppp/active/{session_id}")).await
}

pub async fn list_profiles(router: &MikrotikRouter) -> Result<Vec<PppoeProfileInfo>, String> {
    if router.ros_version_type == "v6" {
        let rows = ros6_command(router, &["/ppp/profile/print"]).await?;
        return Ok(rows
            .into_iter()
            .map(|r| PppoeProfileInfo {
                id: r.get(".id").cloned().unwrap_or_default(),
                name: r.get("name").cloned().unwrap_or_default(),
                local_address: r.get("local-address").cloned().unwrap_or_default(),
                remote_address: r.get("remote-address").cloned().unwrap_or_default(),
                rate_limit: r.get("rate-limit").cloned().unwrap_or_default(),
            })
            .collect());
    }
    let val = ros7_get(router, "/ppp/profile").await?;
    Ok(val
        .as_array()
        .map(|arr| {
            arr.iter()
                .map(|r| PppoeProfileInfo {
                    id: r[".id"].as_str().unwrap_or("").to_string(),
                    name: r["name"].as_str().unwrap_or("").to_string(),
                    local_address: r["local-address"].as_str().unwrap_or("").to_string(),
                    remote_address: r["remote-address"].as_str().unwrap_or("").to_string(),
                    rate_limit: r["rate-limit"].as_str().unwrap_or("").to_string(),
                })
                .collect()
        })
        .unwrap_or_default())
}

pub async fn create_secret(
    router: &MikrotikRouter,
    name: &str,
    password: &str,
    profile: &str,
    comment: Option<&str>,
) -> Result<(), String> {
    if router.ros_version_type == "v6" {
        let n = format!("=name={name}");
        let p = format!("=password={password}");
        let pr = format!("=profile={profile}");
        let c = format!("=comment={}", comment.unwrap_or(""));
        ros6_command(
            router,
            &["/ppp/secret/add", &n, &p, &pr, "=service=pppoe", &c],
        )
        .await
        .map(|_| ())
    } else {
        ros7_post(
            router,
            "/ppp/secret/add",
            json!({
                "name": name,
                "password": password,
                "profile": profile,
                "service": "pppoe",
                "comment": comment.unwrap_or(""),
            }),
        )
        .await
        .map(|_| ())
    }
}

pub async fn toggle_secret(
    router: &MikrotikRouter,
    secret_id: &str,
    disabled: bool,
) -> Result<(), String> {
    let val = if disabled { "true" } else { "false" };
    if router.ros_version_type == "v6" {
        let id_arg = format!("=.id={secret_id}");
        let dis_arg = format!("=disabled={val}");
        ros6_command(router, &["/ppp/secret/set", &id_arg, &dis_arg])
            .await
            .map(|_| ())
    } else {
        ros7_patch(
            router,
            &format!("/ppp/secret/{secret_id}"),
            json!({ "disabled": val }),
        )
        .await
        .map(|_| ())
    }
}

pub async fn delete_secret(router: &MikrotikRouter, secret_id: &str) -> Result<(), String> {
    if router.ros_version_type == "v6" {
        let id_arg = format!("=.id={secret_id}");
        ros6_command(router, &["/ppp/secret/remove", &id_arg])
            .await
            .map(|_| ())
    } else {
        ros7_delete(router, &format!("/ppp/secret/{secret_id}")).await
    }
}

pub async fn rename_secret_if_exists(
    router: &MikrotikRouter,
    old_name: &str,
    new_name: &str,
) -> Result<bool, String> {
    let old_trimmed = old_name.trim();
    let new_trimmed = new_name.trim();
    if old_trimmed.is_empty() || new_trimmed.is_empty() || old_trimmed == new_trimmed {
        return Ok(false);
    }

    if router.ros_version_type == "v6" {
        let query = format!("?name={old_trimmed}");
        let rows = ros6_command(router, &["/ppp/secret/print", &query]).await?;
        let Some(existing_id) = rows.first().and_then(|r| r.get(".id")) else {
            return Ok(false);
        };
        let id_arg = format!("=.id={existing_id}");
        let name_arg = format!("=name={new_trimmed}");
        ros6_command(router, &["/ppp/secret/set", &id_arg, &name_arg]).await?;
        return Ok(true);
    }

    let existing = ros7_get(
        router,
        &format!("/ppp/secret?name={}", encode_query_component(old_trimmed)),
    )
    .await?;
    let Some(existing_id) = existing
        .as_array()
        .and_then(|arr| arr.first())
        .and_then(|item| item[".id"].as_str())
        .filter(|id| !id.is_empty())
    else {
        return Ok(false);
    };

    ros7_patch(
        router,
        &format!("/ppp/secret/{existing_id}"),
        json!({ "name": new_trimmed }),
    )
    .await?;
    Ok(true)
}

pub async fn create_profile(
    router: &MikrotikRouter,
    name: &str,
    local_address: Option<&str>,
    remote_address: Option<&str>,
    rate_limit: Option<&str>,
) -> Result<(), String> {
    if router.ros_version_type == "v6" {
        let n = format!("=name={name}");
        let l = format!("=local-address={}", local_address.unwrap_or(""));
        let r = format!("=remote-address={}", remote_address.unwrap_or(""));
        let rl = format!("=rate-limit={}", rate_limit.unwrap_or(""));
        ros6_command(router, &["/ppp/profile/add", &n, &l, &r, &rl])
            .await
            .map(|_| ())
    } else {
        let mut payload = serde_json::Map::new();
        payload.insert("name".to_string(), json!(name));
        if let Some(la) = local_address.filter(|s| !s.trim().is_empty()) {
            payload.insert("local-address".to_string(), json!(la.trim()));
        }
        if let Some(ra) = remote_address.filter(|s| !s.trim().is_empty()) {
            payload.insert("remote-address".to_string(), json!(ra.trim()));
        }
        if let Some(rl) = rate_limit.filter(|s| !s.trim().is_empty()) {
            payload.insert("rate-limit".to_string(), json!(rl.trim()));
        }
        ros7_post(router, "/ppp/profile/add", Value::Object(payload))
            .await
            .map(|_| ())
    }
}

pub async fn delete_profile(router: &MikrotikRouter, profile_id: &str) -> Result<(), String> {
    if router.ros_version_type == "v6" {
        let id_arg = format!("=.id={profile_id}");
        ros6_command(router, &["/ppp/profile/remove", &id_arg])
            .await
            .map(|_| ())
    } else {
        ros7_delete(router, &format!("/ppp/profile/{profile_id}")).await
    }
}

pub async fn monitor_traffic(
    router: &MikrotikRouter,
    username: &str,
) -> Result<TrafficSample, String> {
    let iface = format!("<pppoe-{username}>");
    if router.ros_version_type == "v6" {
        let iface_arg = format!("=interface={iface}");
        let rows = ros6_command(
            router,
            &["/interface/monitor-traffic", &iface_arg, "=once="],
        )
        .await?;
        let first = rows.first();
        let rx_bps = first
            .and_then(|r| r.get("rx-bits-per-second"))
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(0);
        let tx_bps = first
            .and_then(|r| r.get("tx-bits-per-second"))
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(0);
        return Ok(TrafficSample {
            interface: iface,
            rx_bps,
            tx_bps,
            rx_mbps: (rx_bps as f64) / 1_000_000.0,
            tx_mbps: (tx_bps as f64) / 1_000_000.0,
        });
    }

    let val = ros7_post(
        router,
        "/interface/monitor-traffic",
        json!({ "interface": iface, "once": "" }),
    )
    .await?;
    let entry = val.as_array().and_then(|a| a.first()).unwrap_or(&val);
    let rx_bps = entry["rx-bits-per-second"]
        .as_str()
        .and_then(|s| s.parse::<u64>().ok())
        .or_else(|| entry["rx-bits-per-second"].as_u64())
        .unwrap_or(0);
    let tx_bps = entry["tx-bits-per-second"]
        .as_str()
        .and_then(|s| s.parse::<u64>().ok())
        .or_else(|| entry["tx-bits-per-second"].as_u64())
        .unwrap_or(0);

    Ok(TrafficSample {
        interface: iface,
        rx_bps,
        tx_bps,
        rx_mbps: (rx_bps as f64) / 1_000_000.0,
        tx_mbps: (tx_bps as f64) / 1_000_000.0,
    })
}

fn parse_ros_uptime(raw: &str) -> i64 {
    let mut total: i64 = 0;
    let mut num = 0i64;
    for ch in raw.chars() {
        if let Some(d) = ch.to_digit(10) {
            num = num.saturating_mul(10).saturating_add(i64::from(d));
        } else {
            let mult: i64 = match ch {
                'w' => 7 * 86400,
                'd' => 86400,
                'h' => 3600,
                'm' => 60,
                's' => 1,
                _ => 0,
            };
            total = total.saturating_add(num.saturating_mul(mult));
            num = 0;
        }
    }
    total
}

fn encode_query_component(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for b in raw.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => {
                use std::fmt::Write as _;
                let _ = write!(&mut out, "%{b:02X}");
            }
        }
    }
    out
}

pub async fn ensure_profile_synced(
    router: &MikrotikRouter,
    package: &Package,
) -> Result<&'static str, String> {
    let profile_name = package.mikrotik_profile_name.trim();
    if profile_name.is_empty() {
        return Err(format!(
            "Package '{}' does not have a MikroTik profile name configured.",
            package.name
        ));
    }

    let rate_limit = package.mikrotik_rate_limit();
    let comment = format!("BILLING:{}", package.code);

    if router.ros_version_type == "v6" {
        let q = format!("?name={profile_name}");
        let existing = ros6_command(router, &["/ppp/profile/print", &q]).await?;
        if let Some(row) = existing.first()
            && let Some(id) = row.get(".id")
        {
            let cur_rl = row.get("rate-limit").map(String::as_str).unwrap_or("");
            let cur_comment = row.get("comment").map(String::as_str).unwrap_or("");
            if cur_rl != rate_limit || cur_comment != comment {
                let id_arg = format!("=.id={id}");
                let rl_arg = format!("=rate-limit={rate_limit}");
                let c_arg = format!("=comment={comment}");
                ros6_command(router, &["/ppp/profile/set", &id_arg, &rl_arg, &c_arg]).await?;
                return Ok("updated");
            }
            return Ok("unchanged");
        }

        let n_arg = format!("=name={profile_name}");
        let rl_arg = format!("=rate-limit={rate_limit}");
        let c_arg = format!("=comment={comment}");
        ros6_command(router, &["/ppp/profile/add", &n_arg, &rl_arg, &c_arg]).await?;
        return Ok("created");
    }

    let existing = ros7_get(
        router,
        &format!("/ppp/profile?name={}", encode_query_component(profile_name)),
    )
    .await?;

    if let Some(row) = existing.as_array().and_then(|a| a.first())
        && let Some(id) = row[".id"].as_str().filter(|s| !s.is_empty())
    {
        let cur_rl = row["rate-limit"].as_str().unwrap_or("");
        let cur_comment = row["comment"].as_str().unwrap_or("");
        if cur_rl != rate_limit || cur_comment != comment {
            ros7_patch(
                router,
                &format!("/ppp/profile/{id}"),
                json!({
                    "rate-limit": rate_limit,
                    "comment": comment,
                }),
            )
            .await?;
            return Ok("updated");
        }
        return Ok("unchanged");
    }

    ros7_post(
        router,
        "/ppp/profile/add",
        json!({
            "name": profile_name,
            "rate-limit": rate_limit,
            "comment": comment,
        }),
    )
    .await?;
    Ok("created")
}

pub async fn ensure_isolir_profile_exists(
    router: &MikrotikRouter,
    isolir_profile: &str,
) -> Result<(), String> {
    let profile_name = isolir_profile.trim();
    if profile_name.is_empty() {
        return Ok(());
    }

    if router.ros_version_type == "v6" {
        let q = format!("?name={profile_name}");
        let existing = ros6_command(router, &["/ppp/profile/print", &q]).await?;
        if existing.is_empty() {
            let n_arg = format!("=name={profile_name}");
            ros6_command(router, &["/ppp/profile/add", &n_arg]).await?;
        }
        return Ok(());
    }

    let existing = ros7_get(
        router,
        &format!("/ppp/profile?name={}", encode_query_component(profile_name)),
    )
    .await?;
    let exists = existing
        .as_array()
        .and_then(|a| a.first())
        .and_then(|row| row[".id"].as_str())
        .is_some_and(|id| !id.is_empty());
    if !exists {
        ros7_post(router, "/ppp/profile/add", json!({ "name": profile_name })).await?;
    }
    Ok(())
}

pub async fn provision_subscription(
    subscription: &mut Subscription,
    action: &str,
    trigger_source: &str,
) -> laravel::Result<(bool, String)> {
    let router = MikrotikRouter::find_or_fail(subscription.mikrotik_router_id).await?;
    let package = Package::find_or_fail(subscription.package_id).await?;
    let customer = Customer::find(subscription.customer_id).await?;

    let target_profile = if action == "isolate" {
        subscription
            .isolir_profile_name
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| {
                router
                    .isolir_profile_name
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
            })
            .unwrap_or("ISOLIR")
            .to_string()
    } else {
        package.mikrotik_profile_name.clone()
    };

    let disabled_val = if matches!(
        subscription.status,
        SubscriptionStatus::Suspended | SubscriptionStatus::Terminated
    ) {
        "yes"
    } else {
        "no"
    };
    let comment = format!(
        "BILLING:{}",
        customer
            .as_ref()
            .map(|c| c.customer_code.as_str())
            .unwrap_or("SUB")
    );
    let desired_ip = subscription
        .static_ip_address
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let profile_prep: Result<(), String> = if action == "isolate" {
        ensure_isolir_profile_exists(&router, &target_profile).await
    } else {
        ensure_profile_synced(&router, &package).await.map(|_| ())
    };

    let mut discovered_remote_ip: Option<String> = None;

    let op_result: Result<String, String> = match profile_prep {
        Err(e) => Err(e),
        Ok(()) if router.ros_version_type == "v6" => {
            let query = format!("?name={}", subscription.service_username);
            match ros6_command(&router, &["/ppp/secret/print", &query]).await {
                Ok(found) => {
                    if desired_ip.is_none() {
                        discovered_remote_ip = found
                            .first()
                            .and_then(|r| r.get("remote-address"))
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty());
                    }
                    let pass_arg = format!("=password={}", subscription.service_password_encrypted.as_str());
                    let prof_arg = format!("=profile={target_profile}");
                    let dis_arg = format!("=disabled={disabled_val}");
                    let cmt_arg = format!("=comment={comment}");
                    let ip_arg = desired_ip.map(|ip| format!("=remote-address={ip}"));

                    if let Some(existing) = found.first().and_then(|r| r.get(".id")) {
                        let id_arg = format!("=.id={existing}");
                        let mut words = vec![
                            "/ppp/secret/set",
                            &id_arg,
                            &prof_arg,
                            &pass_arg,
                            &dis_arg,
                            &cmt_arg,
                        ];
                        if let Some(ref ip) = ip_arg {
                            words.push(ip);
                        }
                        ros6_command(&router, &words).await.map(|_| {
                            format!(
                                "Updated PPPoE secret '{}' -> {target_profile}",
                                subscription.service_username
                            )
                        })
                    } else {
                        let name_arg = format!("=name={}", subscription.service_username);
                        let mut words = vec![
                            "/ppp/secret/add",
                            &name_arg,
                            &pass_arg,
                            &prof_arg,
                            "=service=pppoe",
                            &dis_arg,
                            &cmt_arg,
                        ];
                        if let Some(ref ip) = ip_arg {
                            words.push(ip);
                        }
                        ros6_command(&router, &words).await.map(|_| {
                            format!(
                                "Created PPPoE secret '{}' ({target_profile})",
                                subscription.service_username
                            )
                        })
                    }
                }
                Err(e) => Err(e),
            }
        }
        Ok(()) => {
            let secrets = ros7_get(
                &router,
                &format!(
                    "/ppp/secret?name={}",
                    encode_query_component(&subscription.service_username)
                ),
            )
            .await;
            match secrets {
                Ok(val) => {
                    let first_item = val.as_array().and_then(|a| a.first());
                    if desired_ip.is_none() {
                        discovered_remote_ip = first_item
                            .and_then(|item| item["remote-address"].as_str())
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty());
                    }
                    let existing_id = first_item
                        .and_then(|item| item[".id"].as_str())
                        .map(str::to_string);
                    let mut obj = serde_json::Map::new();
                    obj.insert("password".to_string(), json!(subscription.service_password_encrypted.as_str()));
                    obj.insert("profile".to_string(), json!(target_profile));
                    obj.insert("disabled".to_string(), json!(disabled_val));
                    obj.insert("comment".to_string(), json!(comment));
                    if let Some(ip) = desired_ip {
                        obj.insert("remote-address".to_string(), json!(ip));
                    }

                    if let Some(id) = existing_id {
                        ros7_patch(&router, &format!("/ppp/secret/{id}"), Value::Object(obj))
                            .await
                            .map(|_| {
                                format!(
                                    "Updated PPPoE secret '{}' -> {target_profile}",
                                    subscription.service_username
                                )
                            })
                    } else {
                        obj.insert("name".to_string(), json!(subscription.service_username));
                        obj.insert("service".to_string(), json!("pppoe"));
                        ros7_post(&router, "/ppp/secret/add", Value::Object(obj))
                            .await
                            .map(|_| {
                                format!(
                                    "Created PPPoE secret '{}' ({target_profile})",
                                    subscription.service_username
                                )
                            })
                    }
                }
                Err(e) => Err(e),
            }
        }
    };

    let now = laravel::now().timestamp();
    let (ok, msg) = match op_result {
        Ok(m) => {
            update!((*subscription) {
                mikrotik_sync_status: "synced",
                mikrotik_pending_action: None::<String>,
                mikrotik_last_sync_error: None::<String>,
                mikrotik_last_synced_at: Some(now),
            })
            .await?;
            if let Some(remote_ip) = discovered_remote_ip.as_deref() {
                let _ = try_sync_subscription_static_ip(subscription, Some(remote_ip), false).await;
            }
            (true, m)
        }
        Err(e) => {
            let attempts = subscription.mikrotik_sync_attempts + 1;
            update!((*subscription) {
                mikrotik_sync_status: "pending",
                mikrotik_pending_action: Some(action.to_string()),
                mikrotik_sync_attempts: attempts,
                mikrotik_last_sync_error: Some(e.clone()),
            })
            .await?;
            (false, e)
        }
    };

    let log_action = match action {
        "isolate" => "isolate",
        "restore" => "restore",
        "update_profile" => "update_profile",
        _ => "create_secret",
    };

    let _ = create!(MikrotikProvisioningLog {
        subscription_id: subscription.id,
        mikrotik_router_id: router.id,
        action: log_action,
        trigger_source,
        is_success: ok,
        response_message: Some(msg.clone()),
        created_at: Some(now),
    })
    .await;

    Ok((ok, msg))
}

pub async fn reconcile_pending(router_id: Option<i64>) -> laravel::Result<(usize, usize)> {
    let mut pending = Subscription::query()
        .filter(
            Subscription::mikrotik_sync_status.eq("pending")
                | Subscription::mikrotik_sync_status.eq("failed"),
        )
        .order_by(Subscription::id.asc())
        .get()
        .await?;

    if let Some(rid) = router_id {
        pending.retain(|s| s.mikrotik_router_id == rid);
    }

    let mut synced = 0usize;
    let mut failed = 0usize;
    for mut sub in pending {
        let action = sub
            .mikrotik_pending_action
            .clone()
            .unwrap_or_else(|| match sub.status {
                SubscriptionStatus::Isolated => "isolate".to_string(),
                _ => "sync_secret".to_string(),
            });
        let (ok, _) = provision_subscription(&mut sub, &action, "reconciler").await?;
        if ok {
            synced += 1;
        } else {
            failed += 1;
        }
    }

    Ok((synced, failed))
}

pub async fn setup_default_firewall(router: &mut MikrotikRouter) -> laravel::Result<(bool, String)> {
    let res = if router.ros_version_type == "v6" {
        let list_arg = format!("=src-address-list={}", router.isolir_address_list);
        ros6_command(
            router,
            &[
                "/ip/firewall/filter/add",
                "=chain=forward",
                &list_arg,
                "=action=drop",
                "=comment=IQBILL-ISOLIR-DROP",
            ],
        )
        .await
        .map(|_| ())
    } else {
        ros7_post(
            router,
            "/ip/firewall/filter/add",
            json!({
                "chain": "forward",
                "src-address-list": router.isolir_address_list,
                "action": "drop",
                "comment": "IQBILL-ISOLIR-DROP",
            }),
        )
        .await
        .map(|_| ())
    };

    match res {
        Ok(()) => {
            update!((*router) {
                default_firewall_installed_at: Some(laravel::now()),
            })
            .await?;
            Ok((
                true,
                format!("Default isolir firewall rule installed on {}.", router.name),
            ))
        }
        Err(e) => Ok((false, format!("Failed installing firewall rule: {e}"))),
    }
}

enum IpSyncOutcome {
    Updated(String),
    Unchanged,
    KeptExisting,
    Empty,
    Invalid(String),
    Conflict(String, billing::StaticIpConflict),
}

async fn try_sync_subscription_static_ip(
    subscription: &mut Subscription,
    remote_address: Option<&str>,
    overwrite_existing: bool,
) -> laravel::Result<IpSyncOutcome> {
    let Some(raw) = remote_address.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(IpSyncOutcome::Empty);
    };

    let Ok(parsed) = raw.parse::<std::net::IpAddr>() else {
        return Ok(IpSyncOutcome::Invalid(raw.to_string()));
    };
    let normalized = parsed.to_string();

    let current = subscription
        .static_ip_address
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    if current == Some(normalized.as_str()) {
        return Ok(IpSyncOutcome::Unchanged);
    }
    if current.is_some() && !overwrite_existing {
        return Ok(IpSyncOutcome::KeptExisting);
    }

    if let Some(conflict) =
        billing::find_static_ip_conflict(&normalized, Some(subscription.id)).await?
    {
        return Ok(IpSyncOutcome::Conflict(normalized, conflict));
    }

    update!((*subscription) {
        static_ip_address: Some(normalized.clone()),
    })
    .await?;

    Ok(IpSyncOutcome::Updated(normalized))
}

pub async fn sync_ips_from_mikrotik(router: &MikrotikRouter) -> laravel::Result<(bool, String)> {
    let (_, secrets) = match list_pppoe(router).await {
        Ok(data) => data,
        Err(err) => {
            return Ok((
                false,
                format!("Gagal membaca PPPoE secrets dari {}: {err}", router.name),
            ));
        }
    };

    let secret_ip_by_user: HashMap<String, String> = secrets
        .into_iter()
        .filter_map(|s| {
            let name = s.name.trim().to_string();
            let ip = s.remote_address.trim().to_string();
            if name.is_empty() || ip.is_empty() {
                None
            } else {
                Some((name, ip))
            }
        })
        .collect();

    let subs = Subscription::query()
        .filter(Subscription::mikrotik_router_id.eq(router.id))
        .filter(Subscription::status.ne(SubscriptionStatus::Terminated))
        .order_by(Subscription::id.asc())
        .get()
        .await?;

    let mut updated = 0usize;
    let mut unchanged = 0usize;
    let mut skipped_empty = 0usize;
    let mut conflicts = 0usize;

    for mut sub in subs {
        let remote_ip = secret_ip_by_user
            .get(sub.service_username.trim())
            .map(String::as_str);
        match try_sync_subscription_static_ip(&mut sub, remote_ip, true).await? {
            IpSyncOutcome::Updated(_) => updated += 1,
            IpSyncOutcome::Unchanged | IpSyncOutcome::KeptExisting => unchanged += 1,
            IpSyncOutcome::Empty | IpSyncOutcome::Invalid(_) => skipped_empty += 1,
            IpSyncOutcome::Conflict(_, _) => conflicts += 1,
        }
    }

    Ok((
        true,
        format!(
            "Sync IP dari {}: {updated} diperbarui, {unchanged} sudah sesuai, {skipped_empty} dynamic/tanpa IP, {conflicts} bentrok dilewati.",
            router.name
        ),
    ))
}

pub async fn sync_subscription_ip_from_mikrotik(
    subscription: &mut Subscription,
) -> laravel::Result<(bool, String)> {
    let router = MikrotikRouter::find_or_fail(subscription.mikrotik_router_id).await?;
    let secret_remote_ip: Result<Option<Option<String>>, String> =
        if router.ros_version_type == "v6" {
            let query = format!("?name={}", subscription.service_username);
            ros6_command(&router, &["/ppp/secret/print", &query])
                .await
                .map(|rows| {
                    rows.first().map(|r| {
                        r.get("remote-address")
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty())
                    })
                })
        } else {
            ros7_get(
                &router,
                &format!(
                    "/ppp/secret?name={}",
                    encode_query_component(&subscription.service_username)
                ),
            )
            .await
            .map(|val| {
                val.as_array().and_then(|arr| arr.first()).map(|item| {
                    item["remote-address"]
                        .as_str()
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                })
            })
        };

    match secret_remote_ip {
        Err(err) => Ok((
            false,
            format!("Gagal membaca PPPoE secret dari {}: {err}", router.name),
        )),
        Ok(None) => Ok((
            false,
            format!(
                "PPPoE secret '{}' tidak ditemukan di router {}.",
                subscription.service_username, router.name
            ),
        )),
        Ok(Some(remote_ip)) => {
            match try_sync_subscription_static_ip(subscription, remote_ip.as_deref(), true).await? {
                IpSyncOutcome::Updated(ip) => Ok((
                    true,
                    format!(
                        "PPPoE IP {ip} berhasil disinkronkan dari router {}.",
                        router.name
                    ),
                )),
                IpSyncOutcome::Unchanged | IpSyncOutcome::KeptExisting => {
                    let ip_display = subscription
                        .static_ip_address
                        .as_deref()
                        .unwrap_or("-");
                    Ok((
                        true,
                        format!("PPPoE IP sudah sesuai dengan MikroTik ({ip_display})."),
                    ))
                }
                IpSyncOutcome::Empty => Ok((
                    true,
                    format!(
                        "PPPoE secret '{}' di {} belum memiliki Remote Address (Dynamic IP).",
                        subscription.service_username, router.name
                    ),
                )),
                IpSyncOutcome::Invalid(raw) => Ok((
                    false,
                    format!("Remote Address '{raw}' di MikroTik bukan format IPv4/IPv6 yang valid."),
                )),
                IpSyncOutcome::Conflict(ip, conflict) => Ok((
                    false,
                    format!(
                        "IP {ip} di MikroTik bentrok dengan {} ({}, PPPoE: {}).",
                        conflict.customer_name, conflict.customer_code, conflict.service_username
                    ),
                )),
            }
        }
    }
}

pub async fn sync_pppoe_usage() -> laravel::Result<(usize, usize)> {
    let routers = MikrotikRouter::query()
        .filter(MikrotikRouter::is_active.eq(true))
        .get()
        .await?;
    let subs = Subscription::all().await?;
    let mut sub_by_user: HashMap<String, Subscription> = subs
        .into_iter()
        .map(|s| (s.service_username.clone(), s))
        .collect();

    let today = billing::today_jakarta();
    let now = laravel::now().timestamp();
    let mut synced = 0usize;
    let mut errors = 0usize;

    for router in routers {
        let mut iface_counters: HashMap<String, (i64, i64)> = HashMap::new();
        if router.ros_version_type != "v6"
            && let Ok(ifaces) = ros7_get(&router, "/interface").await
            && let Some(arr) = ifaces.as_array()
        {
            for row in arr {
                if let Some(name) = row["name"].as_str() {
                    let rx = row["rx-byte"]
                        .as_str()
                        .and_then(|s| s.parse::<i64>().ok())
                        .or_else(|| row["rx-byte"].as_i64())
                        .unwrap_or(0);
                    let tx = row["tx-byte"]
                        .as_str()
                        .and_then(|s| s.parse::<i64>().ok())
                        .or_else(|| row["tx-byte"].as_i64())
                        .unwrap_or(0);
                    iface_counters.insert(name.to_string(), (rx, tx));
                }
            }
        }

        match list_pppoe(&router).await {
            Ok((sessions, secrets)) => {
                for sec in secrets {
                    if let Some(sub) = sub_by_user.get_mut(&sec.name)
                        && sub.mikrotik_router_id == router.id
                        && sub.status != SubscriptionStatus::Terminated
                    {
                        let _ = try_sync_subscription_static_ip(
                            sub,
                            Some(&sec.remote_address),
                            false,
                        )
                        .await;
                    }
                }

                for sess in sessions {
                    if let Some(sub) = sub_by_user.get(&sess.name) {
                        let iface_key = format!("<pppoe-{}>", sess.name);
                        let (curr_rx, curr_tx) =
                            iface_counters.get(&iface_key).copied().unwrap_or((0, 0));
                        let prev = PppoeUsageLog::query()
                            .filter(PppoeUsageLog::subscription_id.eq(sub.id))
                            .order_by(PppoeUsageLog::id.desc())
                            .first()
                            .await
                            .ok()
                            .flatten();
                        let rx_delta = match prev.as_ref() {
                            Some(p) if curr_rx >= p.last_counter_rx => curr_rx - p.last_counter_rx,
                            _ => curr_rx.max(0),
                        };
                        let tx_delta = match prev.as_ref() {
                            Some(p) if curr_tx >= p.last_counter_tx => curr_tx - p.last_counter_tx,
                            _ => curr_tx.max(0),
                        };
                        let uptime_seconds = parse_ros_uptime(&sess.uptime);

                        let _ = create!(PppoeUsageLog {
                            subscription_id: sub.id,
                            mikrotik_router_id: router.id,
                            session_id: Some(sess.id),
                            address: Some(sess.address),
                            rx_bytes_delta: rx_delta,
                            tx_bytes_delta: tx_delta,
                            last_counter_rx: curr_rx,
                            last_counter_tx: curr_tx,
                            uptime_seconds,
                            recorded_date: today,
                            recorded_at: now,
                        })
                        .await;
                        synced += 1;
                    }
                }
            }
            Err(_) => {
                errors += 1;
            }
        }
    }

    Ok((synced, errors))
}

pub async fn create_router_backup(
    router: &MikrotikRouter,
    notes: Option<&str>,
    actor: Option<&User>,
) -> laravel::Result<MikrotikBackup> {
    let content = if router.ros_version_type == "v6" {
        match ros6_command(router, &["/ppp/secret/print"]).await {
            Ok(rows) => format!(
                "# IQ Bill MikroTik Export ({})\n# Router: {} ({})\n# PPPoE secrets: {}\n",
                billing::today_jakarta(),
                router.name,
                router.host,
                rows.len()
            ),
            Err(e) => format!(
                "# IQ Bill MikroTik Fallback Export ({})\n# Router: {} ({})\n# Note: Router unreachable ({e})\n",
                billing::today_jakarta(),
                router.name,
                router.host
            ),
        }
    } else {
        match ros7_get(router, "/ppp/secret").await {
            Ok(val) => format!(
                "# IQ Bill MikroTik ROS7 Export ({})\n# Router: {} ({})\n{}\n",
                billing::today_jakarta(),
                router.name,
                router.host,
                serde_json::to_string_pretty(&val).unwrap_or_default()
            ),
            Err(e) => format!(
                "# IQ Bill MikroTik Fallback Export ({})\n# Router: {} ({})\n# Note: Router unreachable ({e})\n",
                billing::today_jakarta(),
                router.name,
                router.host
            ),
        }
    };

    let safe_name: String = router
        .name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let ts = laravel::now().timestamp().as_second();
    let filename = format!("mikrotik-{safe_name}-{ts}.rsc");
    let rel_path = format!("storage/app/mikrotik-backups/{filename}");

    let encrypted = format!(
        "IQBILL-ENC-V1:{}",
        laravel::crypt::encrypt_string(&content)?
    );

    tokio::fs::create_dir_all("storage/app/mikrotik-backups")
        .await
        .map_err(|e| laravel::abort_with(500, format!("Failed creating backup dir: {e}")))?;
    tokio::fs::write(&rel_path, encrypted.as_bytes())
        .await
        .map_err(|e| laravel::abort_with(500, format!("Failed writing backup file: {e}")))?;

    create!(MikrotikBackup {
        mikrotik_router_id: router.id,
        backup_type: "export_rsc",
        filename,
        file_path: rel_path,
        file_size_bytes: encrypted.len() as i64,
        notes: notes.map(str::trim).filter(|s| !s.is_empty()).map(str::to_string),
        created_by_user_id: actor.map(|u| u.id),
        created_at: Some(laravel::now()),
    })
    .await
}
