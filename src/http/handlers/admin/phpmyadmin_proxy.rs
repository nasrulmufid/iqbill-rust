use laravel::auth::Authenticated;
use laravel::config::Section;
use laravel::http::client::{Client, reqwest};
use laravel::http::{HeaderValue, Method, StatusCode};
use laravel::inertia;
use laravel::prelude::*;

use crate::config::phpmyadmin::PhpMyAdminConfig;
use crate::http::handlers::admin::database_console;
use crate::models::User;

const PROXY_PREFIX: &str = "/admin/phpmyadmin";

pub async fn handle_root(
    Authenticated(user): Authenticated<User>,
    pma: Section<PhpMyAdminConfig>,
    request: Request,
) -> laravel::Result<Response> {
    if !request.path().ends_with('/') && request.method() == Method::GET {
        let full_url = request.full_url();
        if let Some(tok) = query_param(&full_url, "pma_token") {
            if !database_console::verify_query_token(&user, &request, &tok) {
                return deny_access(&request, "Invalid or expired SuperAdmin database token.");
            }
            return Ok(Redirect::to("/admin/phpmyadmin/").into_response());
        }
        return Ok(Redirect::to("/admin/phpmyadmin/").into_response());
    }
    proxy_request(user, pma, "", request).await
}

pub async fn handle_path(
    Authenticated(user): Authenticated<User>,
    Params(path): Params<String>,
    pma: Section<PhpMyAdminConfig>,
    request: Request,
) -> laravel::Result<Response> {
    proxy_request(user, pma, &path, request).await
}

async fn proxy_request(
    user: User,
    pma: Section<PhpMyAdminConfig>,
    subpath: &str,
    request: Request,
) -> laravel::Result<Response> {
    if !pma.is_enabled() {
        return Err(laravel::abort_with(404, "phpMyAdmin proxy is disabled."));
    }

    let full_url = request.full_url();
    if let Some(tok) = query_param(&full_url, "pma_token") {
        if !database_console::verify_query_token(&user, &request, &tok) {
            return deny_access(&request, "Invalid or expired SuperAdmin database token.");
        }
        if request.method() == Method::GET {
            return Ok(Redirect::to("/admin/phpmyadmin/").into_response());
        }
    }

    if database_console::active_token_for(&user, &request).is_none() {
        return deny_access(
            &request,
            "SuperAdmin database access token is inactive or expired. Activate a session first.",
        );
    }

    let upstream_base = pma.internal_url();
    let clean_subpath = subpath.trim_start_matches('/');
    let raw_query = extract_raw_query(&full_url);

    let mut upstream_url = if clean_subpath.is_empty() {
        format!("{upstream_base}/")
    } else {
        format!("{upstream_base}/{clean_subpath}")
    };
    if let Some(q) = raw_query
        && !q.is_empty()
    {
        upstream_url.push('?');
        upstream_url.push_str(q);
    }

    let http_client = Client::new().configure_transport(|transport| {
        transport.redirect(reqwest::redirect::Policy::none())
    });

    let method = request.method().clone();
    let mut pending = match method {
        Method::GET => http_client.get(&upstream_url),
        Method::POST => http_client.post(&upstream_url),
        Method::PUT => http_client.put(&upstream_url),
        Method::PATCH => http_client.patch(&upstream_url),
        Method::DELETE => http_client.delete(&upstream_url),
        Method::HEAD => http_client.head(&upstream_url),
        _ => {
            return Err(laravel::abort_with(
                405,
                "HTTP method not supported by phpMyAdmin proxy.",
            ));
        }
    };

    for header_name in [
        "accept",
        "accept-language",
        "x-requested-with",
        "user-agent",
        "if-none-match",
        "if-modified-since",
    ] {
        if let Some(val) = request.header(header_name) {
            pending = pending.header(header_name, val);
        }
    }

    if let Some(filtered_cookie) = filter_forwarded_cookies(request.header("cookie")) {
        pending = pending.header("cookie", filtered_cookie);
    }

    let forwarded_proto = if request.is_secure() { "https" } else { "http" };
    pending = pending
        .header("x-forwarded-proto", forwarded_proto)
        .header("x-forwarded-host", request.host())
        .header("x-forwarded-prefix", PROXY_PREFIX);

    if matches!(
        method,
        Method::POST | Method::PUT | Method::PATCH | Method::DELETE
    ) && let Some(body) = request.content()
    {
        let content_type = request
            .header("content-type")
            .unwrap_or("application/x-www-form-urlencoded");
        pending = pending.body(body.to_vec(), content_type);
    }

    let upstream_res = match pending.await {
        Ok(res) => res,
        Err(err) => {
            return Ok(format!(
                "Unable to reach internal phpMyAdmin container ({upstream_base}): {err}"
            )
            .with_status(StatusCode::BAD_GATEWAY)
            .with_header("content-type", "text/plain; charset=utf-8"));
        }
    };

    let status = upstream_res.status();
    let upstream_headers = upstream_res.headers().clone();
    let body_bytes = upstream_res.bytes().to_vec();

    let mut response = (status, body_bytes).into_response();
    let out_headers = response.headers_mut();

    for name in [
        "content-type",
        "content-disposition",
        "cache-control",
        "etag",
        "last-modified",
        "vary",
        "pragma",
        "expires",
    ] {
        if let Some(val) = upstream_headers.get(name) {
            out_headers.insert(name, val.clone());
        }
    }

    if let Some(loc_val) = upstream_headers.get("location")
        && let Ok(loc_str) = loc_val.to_str()
    {
        let rewritten = rewrite_location(loc_str, &upstream_base);
        if let Ok(hv) = HeaderValue::from_str(&rewritten) {
            out_headers.insert("location", hv);
        }
    }

    for cookie_val in upstream_headers.get_all("set-cookie") {
        if let Ok(raw_cookie) = cookie_val.to_str() {
            let rewritten = rewrite_set_cookie_path(raw_cookie);
            if let Ok(hv) = HeaderValue::from_str(&rewritten) {
                out_headers.append("set-cookie", hv);
            }
        }
    }

    out_headers.insert("x-robots-tag", HeaderValue::from_static("noindex, nofollow"));

    Ok(response)
}

fn deny_access(request: &Request, msg: &str) -> laravel::Result<Response> {
    if request.method() == Method::GET && !request.wants_json() && !request.expects_json() {
        let _ = inertia::flash("error", msg);
        return Ok(Redirect::to("/admin/database").into_response());
    }
    Err(laravel::abort_with(403, msg.to_string()))
}

fn extract_raw_query(full_url: &str) -> Option<&str> {
    let (_, query) = full_url.split_once('?')?;
    Some(query)
}

fn query_param(full_url: &str, key: &str) -> Option<String> {
    let query = extract_raw_query(full_url)?;
    for pair in query.split('&') {
        let (k, v) = pair.split_once('=')?;
        if k == key && !v.is_empty() {
            return Some(percent_decode(v));
        }
    }
    None
}

fn percent_decode(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3])
            && let Ok(val) = u8::from_str_radix(hex, 16)
        {
            out.push(val);
            i += 3;
            continue;
        }
        if bytes[i] == b'+' {
            out.push(b' ');
        } else {
            out.push(bytes[i]);
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn filter_forwarded_cookies(raw_cookie_header: Option<&str>) -> Option<String> {
    let header = raw_cookie_header?;
    let cfg = laravel::config();
    let session_cookie = cfg.session.cookie.as_str();
    let kept: Vec<&str> = header
        .split(';')
        .map(str::trim)
        .filter(|part| {
            let Some((name, _)) = part.split_once('=') else {
                return false;
            };
            let n = name.trim();
            !n.eq_ignore_ascii_case(session_cookie) && !n.eq_ignore_ascii_case("XSRF-TOKEN")
        })
        .collect();

    if kept.is_empty() {
        None
    } else {
        Some(kept.join("; "))
    }
}

fn strip_default_port(base: &str) -> &str {
    if base.starts_with("http://") {
        base.strip_suffix(":80").unwrap_or(base)
    } else if base.starts_with("https://") {
        base.strip_suffix(":443").unwrap_or(base)
    } else {
        base
    }
}

fn rewrite_location(location: &str, upstream_base: &str) -> String {
    let trimmed = location.trim();
    if trimmed.starts_with(PROXY_PREFIX) {
        return trimmed.to_string();
    }
    let normalized_base = strip_default_port(upstream_base);
    for candidate in [upstream_base, normalized_base] {
        if let Some(rest) = trimmed.strip_prefix(candidate) {
            if rest.starts_with('/') {
                return format!("{PROXY_PREFIX}{rest}");
            }
            return format!("{PROXY_PREFIX}/{rest}");
        }
    }
    if trimmed.starts_with('/') && !trimmed.starts_with("//") {
        return format!("{PROXY_PREFIX}{trimmed}");
    }
    trimmed.to_string()
}

fn rewrite_set_cookie_path(raw: &str) -> String {
    let mut replaced = false;
    let parts: Vec<String> = raw
        .split(';')
        .map(|segment| {
            let trimmed = segment.trim();
            if let Some((k, _)) = trimmed.split_once('=')
                && k.trim().eq_ignore_ascii_case("path")
            {
                replaced = true;
                return format!("Path={PROXY_PREFIX}");
            }
            trimmed.to_string()
        })
        .collect();

    if replaced {
        parts.join("; ")
    } else {
        format!("{raw}; Path={PROXY_PREFIX}")
    }
}
