use std::collections::{HashMap, HashSet};
use std::io::Cursor;

use calamine::{Data, Reader, Xlsx};
use laravel::model::{create, update};
use laravel::numeric::Decimal;
use laravel::time::{Timestamp, civil::Date};
use rust_xlsxwriter::Workbook;
use serde::Serialize;

use crate::actions::billing::{
    add_days, default_portal_username, generate_unique_customer_code, issue_invoice_with_options,
    normalize_whatsapp_phone, today_jakarta,
};
use crate::models::{
    CompanySetting, Customer, Invoice, InvoiceStatus, MikrotikRouter, Package, Payment,
    PaymentStatus, Subscription, SubscriptionStatus, User, UserRole,
};

const MAX_IMPORT_ROWS: usize = 5000;

pub fn neutralize_spreadsheet_cell(value: &str) -> String {
    if value.is_empty() {
        return String::new();
    }

    let trimmed_start = value.trim_start_matches([' ', '\t', '\r', '\n']);
    let dangerous_prefix = trimmed_start.starts_with(['=', '+', '-', '@'])
        || value.starts_with(['\t', '\r']);

    if dangerous_prefix {
        format!("'{value}")
    } else {
        value.to_string()
    }
}

pub async fn export_customers_xlsx() -> laravel::Result<Vec<u8>> {
    let customers = Customer::query()
        .order_by(Customer::id.asc())
        .get()
        .await?;

    let packages: HashMap<i64, Package> = Package::all()
        .await?
        .into_iter()
        .map(|p| (p.id, p))
        .collect();
    let routers: HashMap<i64, MikrotikRouter> = MikrotikRouter::all()
        .await?
        .into_iter()
        .map(|r| (r.id, r))
        .collect();
    let subscriptions = Subscription::query()
        .order_by(Subscription::id.asc())
        .get()
        .await?;

    let mut sub_by_customer: HashMap<i64, Subscription> = HashMap::new();
    for sub in subscriptions {
        sub_by_customer.entry(sub.customer_id).or_insert(sub);
    }

    let mut workbook = Workbook::new();
    let sheet = workbook.add_worksheet();
    let headers = [
        "Customer Code",
        "Full Name",
        "WhatsApp",
        "Email",
        "Tax / ID Number",
        "Installation Address",
        "Package",
        "Router",
        "PPPoE Username",
        "Expired Day",
        "Isolir Day",
        "Auto Isolate",
        "Service Status",
    ];
    for (col, h) in headers.iter().enumerate() {
        sheet
            .write_string(0, col as u16, *h)
            .map_err(|e| laravel::abort_with(500, format!("XLSX error: {e}")))?;
    }

    for (idx, c) in customers.iter().enumerate() {
        let row = (idx + 1) as u32;
        let sub = sub_by_customer.get(&c.id);
        let pkg_code = sub
            .and_then(|s| packages.get(&s.package_id))
            .map(|p| p.code.as_str())
            .unwrap_or("");
        let router_name = sub
            .and_then(|s| routers.get(&s.mikrotik_router_id))
            .map(|r| r.name.as_str())
            .unwrap_or("");

        let values = [
            neutralize_spreadsheet_cell(&c.customer_code),
            neutralize_spreadsheet_cell(&c.full_name),
            neutralize_spreadsheet_cell(&c.phone_whatsapp),
            neutralize_spreadsheet_cell(c.email.as_deref().unwrap_or("")),
            neutralize_spreadsheet_cell(c.nik_npwp.as_deref().unwrap_or("")),
            neutralize_spreadsheet_cell(&c.installation_address),
            neutralize_spreadsheet_cell(pkg_code),
            neutralize_spreadsheet_cell(router_name),
            neutralize_spreadsheet_cell(sub.map(|s| s.service_username.as_str()).unwrap_or("")),
            sub.map(|s| format_date_dmy(s.next_billing_date))
                .unwrap_or_default(),
            sub.and_then(|s| s.isolir_day)
                .map(|d| d.to_string())
                .unwrap_or_default(),
            sub.map(|s| if s.auto_isolate { "YES" } else { "NO" })
                .unwrap_or("")
                .to_string(),
            sub.map(|s| format!("{:?}", s.status).to_lowercase())
                .unwrap_or_else(|| "-".to_string()),
        ];

        for (col, v) in values.iter().enumerate() {
            sheet
                .write_string(row, col as u16, v)
                .map_err(|e| laravel::abort_with(500, format!("XLSX error: {e}")))?;
        }
    }

    workbook
        .save_to_buffer()
        .map_err(|e| laravel::abort_with(500, format!("XLSX save error: {e}")))
}

pub async fn customer_template_xlsx() -> laravel::Result<Vec<u8>> {
    let default_pkg = Package::query()
        .order_by(Package::id.asc())
        .first()
        .await?
        .map(|p| p.code)
        .unwrap_or_else(|| "HOME-20M".to_string());
    let default_router = MikrotikRouter::query()
        .order_by(MikrotikRouter::id.asc())
        .first()
        .await?
        .map(|r| r.name)
        .unwrap_or_else(|| "NAS-CORE-01".to_string());
    let sample_expired = format_date_dmy(add_days(today_jakarta(), 30));

    let mut workbook = Workbook::new();
    let sheet = workbook.add_worksheet();
    let headers = [
        "customer_code",
        "full_name",
        "phone_whatsapp",
        "email",
        "installation_address",
        "package_code",
        "router_name",
        "service_username",
        "service_password",
        "expired_day",
        "billing_day",
        "isolir_day",
        "auto_isolate",
    ];
    let sample = [
        "CUST-20260099",
        "Example Customer",
        "6281234567890",
        "customer@example.com",
        "Jl. Sudirman No. 12",
        default_pkg.as_str(),
        default_router.as_str(),
        "example.pppoe",
        "secret123",
        sample_expired.as_str(),
        "10",
        "10",
        "1",
    ];

    for (col, h) in headers.iter().enumerate() {
        sheet
            .write_string(0, col as u16, *h)
            .map_err(|e| laravel::abort_with(500, format!("XLSX error: {e}")))?;
    }
    for (col, s) in sample.iter().enumerate() {
        sheet
            .write_string(1, col as u16, *s)
            .map_err(|e| laravel::abort_with(500, format!("XLSX error: {e}")))?;
    }

    workbook
        .save_to_buffer()
        .map_err(|e| laravel::abort_with(500, format!("XLSX save error: {e}")))
}

#[derive(Debug, Clone, Serialize)]
pub struct ImportRowFailure {
    pub row: usize,
    pub customer_code: String,
    pub full_name: String,
    pub service_username: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ImportResult {
    pub total_rows: usize,
    pub imported: usize,
    pub updated: usize,
    pub failed: usize,
    pub isolated: usize,
    pub invoices_created: usize,
    pub errors: Vec<String>,
    pub failures: Vec<ImportRowFailure>,
}

pub fn format_date_dmy(date: Date) -> String {
    format!("{:02}-{:02}-{:04}", date.day(), date.month(), date.year())
}

pub fn excel_serial_to_date(serial: f64) -> Option<Date> {
    if !serial.is_finite() || serial < 1.0 || serial > 2958465.0 {
        return None;
    }
    // Excel's 1900 date system treats 1900 as a leap year; 1899-12-30 aligns all dates >= 1900-03-01...
    let epoch = Date::constant(1899, 12, 30);
    Some(add_days(epoch, serial.floor() as i64))
}

pub fn parse_expired_date(raw: &str) -> Result<Date, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("empty date".to_string());
    }

    // Strip optional time portion from ISO strings such as "2026-12-16T00:00:00" or "16-12-2026 00:00"...
    let date_part = trimmed
        .split(['T', ' '])
        .next()
        .unwrap_or(trimmed)
        .trim();

    if let Ok(date) = date_part.parse::<Date>() {
        return Ok(date);
    }

    let sep = if date_part.contains('-') {
        Some('-')
    } else if date_part.contains('/') {
        Some('/')
    } else {
        None
    };

    if let Some(sep) = sep {
        let parts: Vec<&str> = date_part.split(sep).collect();
        if parts.len() == 3
            && let (Ok(a), Ok(b), Ok(c)) = (
                parts[0].parse::<i32>(),
                parts[1].parse::<i32>(),
                parts[2].parse::<i32>(),
            )
        {
            let (year, month, day) = if parts[0].len() == 4 {
                (a, b, c)
            } else if parts[2].len() == 4 {
                (c, b, a)
            } else {
                return Err(format!(
                    "invalid date '{trimmed}' (use DD-MM-YYYY or YYYY-MM-DD)"
                ));
            };

            if let (Ok(y), Ok(m), Ok(d)) = (
                i16::try_from(year),
                i8::try_from(month),
                i8::try_from(day),
            ) && let Ok(date) = Date::new(y, m, d)
            {
                return Ok(date);
            }
        }
    }

    if let Ok(serial) = date_part.parse::<f64>()
        && let Some(date) = excel_serial_to_date(serial)
    {
        return Ok(date);
    }

    Err(format!(
        "invalid date '{trimmed}' (use DD-MM-YYYY or YYYY-MM-DD)"
    ))
}

fn push_row_failure(
    errors: &mut Vec<String>,
    failures: &mut Vec<ImportRowFailure>,
    row: usize,
    customer_code: &str,
    full_name: &str,
    service_username: &str,
    reason: String,
) {
    errors.push(format!("Row {row}: {reason}"));
    failures.push(ImportRowFailure {
        row,
        customer_code: customer_code.to_string(),
        full_name: full_name.to_string(),
        service_username: service_username.to_string(),
        reason,
    });
}

pub async fn import_customers(ext: &str, bytes: &[u8]) -> laravel::Result<ImportResult> {
    let rows = if ext.eq_ignore_ascii_case("csv") {
        parse_csv_rows(bytes)?
    } else {
        parse_xlsx_rows(bytes)?
    };

    if rows.len() < 2 {
        let reason = "File is empty or contains header row only.".to_string();
        return Ok(ImportResult {
            total_rows: 0,
            imported: 0,
            updated: 0,
            failed: 1,
            isolated: 0,
            invoices_created: 0,
            errors: vec![reason.clone()],
            failures: vec![ImportRowFailure {
                row: 1,
                customer_code: String::new(),
                full_name: String::new(),
                service_username: String::new(),
                reason,
            }],
        });
    }

    let total_rows = rows.len() - 1;
    if total_rows > MAX_IMPORT_ROWS {
        let reason = format!("Import exceeds maximum of {MAX_IMPORT_ROWS} rows.");
        return Ok(ImportResult {
            total_rows,
            imported: 0,
            updated: 0,
            failed: total_rows,
            isolated: 0,
            invoices_created: 0,
            errors: vec![reason.clone()],
            failures: vec![ImportRowFailure {
                row: 1,
                customer_code: String::new(),
                full_name: String::new(),
                service_username: String::new(),
                reason,
            }],
        });
    }

    let header_map: HashMap<String, usize> = rows[0]
        .iter()
        .enumerate()
        .map(|(i, h)| (h.trim().to_lowercase().replace(' ', "_"), i))
        .collect();

    let packages_by_code: HashMap<String, Package> = Package::all()
        .await?
        .into_iter()
        .map(|p| (p.code.to_uppercase(), p))
        .collect();
    let routers_by_name: HashMap<String, MikrotikRouter> = MikrotikRouter::all()
        .await?
        .into_iter()
        .map(|r| (r.name.to_lowercase(), r))
        .collect();
    let settings = CompanySetting::current().await?;

    let mut imported = 0usize;
    let mut updated = 0usize;
    let mut isolated = 0usize;
    let mut invoices_created = 0usize;
    let mut errors = Vec::new();
    let mut failures = Vec::new();
    let mut seen_service_usernames: HashSet<String> = HashSet::new();
    let today = today_jakarta();
    let lookahead = add_days(today, i64::from(settings.default_due_days.max(1)));

    for (idx, row) in rows.iter().skip(1).enumerate() {
        let line_no = idx + 2;
        let get = |key: &str| -> String {
            header_map
                .get(key)
                .and_then(|&col| row.get(col))
                .map(|s| s.trim().to_string())
                .unwrap_or_default()
        };

        let full_name = {
            let v = get("full_name");
            if v.is_empty() { get("nama_lengkap") } else { v }
        };
        let raw_phone = {
            let v = get("phone_whatsapp");
            if v.is_empty() { get("no_whatsapp") } else { v }
        };
        let address = {
            let v = get("installation_address");
            if v.is_empty() { get("alamat") } else { v }
        };
        let code_raw = {
            let v = get("customer_code");
            if v.is_empty() { get("kode_pelanggan") } else { v }
        };
        let pkg_code = get("package_code").to_uppercase();
        let router_name = get("router_name").to_lowercase();
        let svc_user = get("service_username");
        let raw_expired = ["expired_day", "expired_date", "tanggal_expired", "masa_aktif"]
            .into_iter()
            .map(get)
            .find(|v| !v.is_empty())
            .unwrap_or_default();
        let raw_billing_day = get("billing_day");
        let raw_isolir_day = get("isolir_day");

        // Validate all row fields up front so a failed row never leaves an orphan customer record...
        let mut row_issues: Vec<String> = Vec::new();
        if full_name.is_empty() {
            row_issues.push("full_name is required".to_string());
        }
        let phone = normalize_whatsapp_phone(&raw_phone);
        if raw_phone.is_empty() {
            row_issues.push("phone_whatsapp is required".to_string());
        } else if phone.len() < 8 {
            row_issues.push(format!(
                "phone_whatsapp '{raw_phone}' is invalid (minimum 8 digits)"
            ));
        }

        let email = {
            let e = get("email").to_lowercase();
            if e.is_empty() {
                None
            } else if !e.contains('@') || !e.contains('.') {
                row_issues.push(format!("email '{e}' is invalid"));
                None
            } else {
                Some(e)
            }
        };

        let has_service_fields = !pkg_code.is_empty()
            || !router_name.is_empty()
            || !svc_user.is_empty()
            || !raw_expired.is_empty();

        let mut validated_pkg: Option<&Package> = None;
        let mut validated_router: Option<&MikrotikRouter> = None;
        let mut expired_date: Option<Date> = None;
        let mut parsed_billing_day: Option<i16> = None;
        let mut parsed_isolir_day: Option<i16> = None;

        if has_service_fields {
            if pkg_code.is_empty() {
                row_issues.push("package_code is required when importing service data".to_string());
            } else if let Some(pkg) = packages_by_code.get(&pkg_code) {
                validated_pkg = Some(pkg);
            } else {
                row_issues.push(format!("package '{pkg_code}' not found"));
            }

            if router_name.is_empty() {
                row_issues.push("router_name is required when importing service data".to_string());
            } else if let Some(router) = routers_by_name.get(&router_name) {
                validated_router = Some(router);
            } else {
                row_issues.push(format!("router '{router_name}' not found"));
            }

            if svc_user.is_empty() {
                row_issues
                    .push("service_username is required when importing service data".to_string());
            } else if !seen_service_usernames.insert(svc_user.to_lowercase()) {
                row_issues.push(format!("duplicate service_username '{svc_user}' in file"));
            }

            if !raw_expired.is_empty() {
                match parse_expired_date(&raw_expired) {
                    Ok(date) => expired_date = Some(date),
                    Err(err) => row_issues.push(format!("expired_day {err}")),
                }
            }

            if !raw_billing_day.is_empty() {
                match raw_billing_day.parse::<i16>() {
                    Ok(d) if (1..=28).contains(&d) => parsed_billing_day = Some(d),
                    _ => row_issues.push(format!(
                        "billing_day '{raw_billing_day}' must be a number between 1 and 28"
                    )),
                }
            }

            if !raw_isolir_day.is_empty() {
                match raw_isolir_day.parse::<i16>() {
                    Ok(d) if (1..=31).contains(&d) => parsed_isolir_day = Some(d),
                    _ => row_issues.push(format!(
                        "isolir_day '{raw_isolir_day}' must be a number between 1 and 31"
                    )),
                }
            }
        }

        let existing_sub = if has_service_fields && !svc_user.is_empty() {
            Subscription::query()
                .filter(Subscription::service_username.eq(&svc_user))
                .first()
                .await?
        } else {
            None
        };

        let existing_customer_by_code = if !code_raw.is_empty() {
            Customer::query()
                .filter(Customer::customer_code.eq(&code_raw))
                .first()
                .await?
        } else {
            None
        };

        // Prevent cross-customer collision if service_username already belongs to a different customer...
        if let (Some(sub), Some(cust)) = (&existing_sub, &existing_customer_by_code)
            && sub.customer_id != cust.id
        {
            row_issues.push(format!(
                "service_username '{svc_user}' already belongs to another customer"
            ));
        }

        if !row_issues.is_empty() {
            push_row_failure(
                &mut errors,
                &mut failures,
                line_no,
                &code_raw,
                &full_name,
                &svc_user,
                row_issues.join("; "),
            );
            continue;
        }

        // Anti-duplicate re-import: when customer_code is omitted, match customer via existing service_username...
        let matched_existing_customer = match existing_customer_by_code {
            Some(c) => Some(c),
            None => match &existing_sub {
                Some(sub) => Customer::find(sub.customer_id).await?,
                None => None,
            },
        };

        let address = if address.is_empty() {
            "-".to_string()
        } else {
            address
        };

        let customer = if let Some(mut existing) = matched_existing_customer {
            if let Err(err) = update!(existing {
                full_name: full_name.as_str(),
                phone_whatsapp: phone.as_str(),
                email: email.clone(),
                installation_address: address.as_str(),
            })
            .await
            {
                push_row_failure(
                    &mut errors,
                    &mut failures,
                    line_no,
                    &existing.customer_code,
                    &full_name,
                    &svc_user,
                    format!("failed updating customer: {err}"),
                );
                continue;
            }
            updated += 1;
            existing
        } else {
            let code = if code_raw.is_empty() {
                generate_unique_customer_code().await?
            } else {
                code_raw.clone()
            };
            let portal_username = default_portal_username(&code);
            let user_id = if !User::query()
                .filter(User::username.eq(&portal_username))
                .exists()
                .await?
            {
                let random_pw = random_import_password(&code, line_no);
                match create!(User {
                    name: full_name.as_str(),
                    email: None::<String>,
                    username: Some(portal_username),
                    phone: None::<String>,
                    email_verified_at: Some(laravel::now()),
                    password: random_pw.as_str(),
                    role: UserRole::Customer,
                    is_active: true,
                    must_change_password: false,
                    password_changed_at: None::<Timestamp>,
                    last_login_at: None::<Timestamp>,
                })
                .await
                {
                    Ok(u) => Some(u.id),
                    Err(err) => {
                        push_row_failure(
                            &mut errors,
                            &mut failures,
                            line_no,
                            &code,
                            &full_name,
                            &svc_user,
                            format!("failed creating portal user: {err}"),
                        );
                        continue;
                    }
                }
            } else {
                None
            };

            match create!(Customer {
                user_id,
                customer_code: code.clone(),
                full_name: full_name.as_str(),
                nik_npwp: None::<String>,
                phone_whatsapp: phone.as_str(),
                email,
                installation_address: address.as_str(),
                latitude: None::<Decimal>,
                longitude: None::<Decimal>,
            })
            .await
            {
                Ok(created) => {
                    imported += 1;
                    created
                }
                Err(err) => {
                    push_row_failure(
                        &mut errors,
                        &mut failures,
                        line_no,
                        &code,
                        &full_name,
                        &svc_user,
                        format!("failed creating customer: {err}"),
                    );
                    continue;
                }
            }
        };

        if let (Some(pkg), Some(router)) = (validated_pkg, validated_router) {
            let default_billing_day = expired_date
                .map(|d| i16::from(d.day()).clamp(1, 28))
                .unwrap_or_else(|| i16::from(today.day()).clamp(1, 28));
            let default_isolir_day = expired_date
                .map(|d| i16::from(d.day()).clamp(1, 31))
                .unwrap_or(default_billing_day);

            let billing_day = parsed_billing_day.unwrap_or(default_billing_day);
            let isolir_day = parsed_isolir_day.unwrap_or(default_isolir_day);
            let auto_isolate = !matches!(
                get("auto_isolate").to_lowercase().as_str(),
                "0" | "false" | "no"
            );
            let svc_pass = {
                let p = get("service_password");
                if p.is_empty() {
                    random_import_password(&svc_user, line_no)
                } else {
                    p
                }
            };

            let is_expired = expired_date.is_some_and(|d| d < today);
            let should_isolate = is_expired && auto_isolate;
            let now = laravel::now().timestamp();

            let target_sub = if let Some(mut sub) = existing_sub {
                if let Some(exp) = expired_date {
                    let update_res = if should_isolate {
                        update!(sub {
                            billing_day,
                            isolir_day: Some(isolir_day),
                            auto_isolate,
                            next_billing_date: exp,
                            status: SubscriptionStatus::Isolated,
                            isolated_at: Some(sub.isolated_at.unwrap_or(now)),
                            mikrotik_sync_status: "pending",
                            mikrotik_pending_action: Some("isolate".to_string()),
                        })
                        .await
                    } else if sub.status == SubscriptionStatus::Isolated && exp >= today {
                        update!(sub {
                            billing_day,
                            isolir_day: Some(isolir_day),
                            auto_isolate,
                            next_billing_date: exp,
                            status: SubscriptionStatus::Active,
                            isolated_at: None::<Timestamp>,
                            mikrotik_sync_status: "pending",
                            mikrotik_pending_action: Some("restore".to_string()),
                        })
                        .await
                    } else {
                        update!(sub {
                            billing_day,
                            isolir_day: Some(isolir_day),
                            auto_isolate,
                            next_billing_date: exp,
                        })
                        .await
                    };

                    if let Err(err) = update_res {
                        push_row_failure(
                            &mut errors,
                            &mut failures,
                            line_no,
                            &customer.customer_code,
                            &full_name,
                            &svc_user,
                            format!("failed updating subscription: {err}"),
                        );
                        continue;
                    }
                    if should_isolate {
                        isolated += 1;
                    }
                    Some(sub)
                } else {
                    None
                }
            } else {
                let status = if should_isolate {
                    SubscriptionStatus::Isolated
                } else {
                    SubscriptionStatus::Active
                };
                let pending_action = if should_isolate {
                    "isolate"
                } else {
                    "sync_secret"
                };

                match create!(Subscription {
                    customer_id: customer.id,
                    package_id: pkg.id,
                    mikrotik_router_id: router.id,
                    service_username: svc_user.clone(),
                    service_password_encrypted: svc_pass.as_str(),
                    static_ip_address: None::<String>,
                    isolir_profile_name: None::<String>,
                    billing_day,
                    isolir_day: Some(isolir_day),
                    auto_isolate,
                    next_billing_date: expired_date.unwrap_or(today),
                    status,
                    activated_at: Some(now),
                    isolated_at: should_isolate.then_some(now),
                    mikrotik_sync_status: "pending",
                    mikrotik_pending_action: Some(pending_action.to_string()),
                    mikrotik_pending_notify: false,
                    mikrotik_pending_invoice_id: None::<i64>,
                    mikrotik_sync_attempts: 0,
                    mikrotik_last_sync_error: None::<String>,
                    mikrotik_last_synced_at: None::<Timestamp>,
                })
                .await
                {
                    Ok(created_sub) => {
                        if should_isolate {
                            isolated += 1;
                        }
                        Some(created_sub)
                    }
                    Err(err) => {
                        push_row_failure(
                            &mut errors,
                            &mut failures,
                            line_no,
                            &customer.customer_code,
                            &full_name,
                            &svc_user,
                            format!("failed creating subscription: {err}"),
                        );
                        continue;
                    }
                }
            };

            if let (Some(sub), Some(exp)) = (target_sub, expired_date)
                && exp <= lookahead
            {
                let has_open_invoice = Invoice::query()
                    .filter(
                        Invoice::subscription_id.eq(sub.id)
                            & (Invoice::status.eq(InvoiceStatus::Unpaid)
                                | Invoice::status.eq(InvoiceStatus::Overdue)),
                    )
                    .exists()
                    .await?;

                if !has_open_invoice {
                    let initial_status = if exp < today {
                        InvoiceStatus::Overdue
                    } else {
                        InvoiceStatus::Unpaid
                    };
                    match issue_invoice_with_options(&sub, Some(exp), Some(initial_status)).await {
                        Ok(Some(_)) => invoices_created += 1,
                        Ok(None) => {}
                        Err(err) => {
                            push_row_failure(
                                &mut errors,
                                &mut failures,
                                line_no,
                                &customer.customer_code,
                                &full_name,
                                &svc_user,
                                format!("subscription saved, but failed issuing invoice: {err}"),
                            );
                        }
                    }
                }
            }
        }
    }

    let failed = failures.len();
    Ok(ImportResult {
        total_rows,
        imported,
        updated,
        failed,
        isolated,
        invoices_created,
        errors,
        failures,
    })
}

fn random_import_password(seed: &str, line_no: usize) -> String {
    use sha2::{Digest, Sha256};
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let mut hasher = Sha256::new();
    hasher.update(seed.as_bytes());
    hasher.update(line_no.to_le_bytes());
    hasher.update(nanos.to_le_bytes());
    let digest = hasher.finalize();
    const CHARS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789";
    digest
        .iter()
        .take(12)
        .map(|b| CHARS[(*b as usize) % CHARS.len()] as char)
        .collect()
}

pub async fn export_finance_xlsx(
    from: Option<Date>,
    to: Option<Date>,
) -> laravel::Result<Vec<u8>> {
    let payments = Payment::query()
        .filter(Payment::status.eq(PaymentStatus::Paid))
        .order_by(Payment::paid_at.desc())
        .get()
        .await?;

    let invoices: HashMap<i64, Invoice> = Invoice::all()
        .await?
        .into_iter()
        .map(|i| (i.id, i))
        .collect();
    let customers: HashMap<i64, Customer> = Customer::all()
        .await?
        .into_iter()
        .map(|c| (c.id, c))
        .collect();

    let mut workbook = Workbook::new();
    let sheet = workbook.add_worksheet();
    let headers = [
        "Paid Date",
        "Payment Code",
        "Invoice",
        "Customer",
        "Channel",
        "Gross",
        "Gateway Fee",
        "Net",
    ];
    for (col, h) in headers.iter().enumerate() {
        sheet
            .write_string(0, col as u16, *h)
            .map_err(|e| laravel::abort_with(500, format!("XLSX error: {e}")))?;
    }

    let mut row_idx = 1u32;
    for p in payments {
        if let Some(paid_at) = p.paid_at {
            let paid_date = paid_at
                .in_tz("Asia/Jakarta")
                .unwrap_or_else(|_| paid_at.in_tz("UTC").expect("utc"))
                .date();
            if from.is_some_and(|f| paid_date < f) || to.is_some_and(|t| paid_date > t) {
                continue;
            }
        }

        let paid_str = p
            .paid_at
            .map(|t| {
                t.in_tz("Asia/Jakarta")
                    .map(|z| z.strftime("%Y-%m-%d %H:%M").to_string())
                    .unwrap_or_else(|_| t.to_string())
            })
            .unwrap_or_else(|| "-".to_string());

        let inv = invoices.get(&p.invoice_id);
        let cust_name = inv
            .and_then(|i| customers.get(&i.customer_id))
            .map(|c| c.full_name.as_str())
            .unwrap_or("-");

        sheet
            .write_string(row_idx, 0, neutralize_spreadsheet_cell(&paid_str))
            .map_err(|e| laravel::abort_with(500, format!("XLSX error: {e}")))?;
        sheet
            .write_string(row_idx, 1, neutralize_spreadsheet_cell(&p.payment_code))
            .map_err(|e| laravel::abort_with(500, format!("XLSX error: {e}")))?;
        sheet
            .write_string(
                row_idx,
                2,
                neutralize_spreadsheet_cell(inv.map(|i| i.invoice_number.as_str()).unwrap_or("-")),
            )
            .map_err(|e| laravel::abort_with(500, format!("XLSX error: {e}")))?;
        sheet
            .write_string(row_idx, 3, neutralize_spreadsheet_cell(cust_name))
            .map_err(|e| laravel::abort_with(500, format!("XLSX error: {e}")))?;
        sheet
            .write_string(row_idx, 4, neutralize_spreadsheet_cell(&p.gateway))
            .map_err(|e| laravel::abort_with(500, format!("XLSX error: {e}")))?;
        sheet
            .write_number(row_idx, 5, p.amount.to_string().parse::<f64>().unwrap_or(0.0))
            .map_err(|e| laravel::abort_with(500, format!("XLSX error: {e}")))?;
        sheet
            .write_number(
                row_idx,
                6,
                p.gateway_fee.to_string().parse::<f64>().unwrap_or(0.0),
            )
            .map_err(|e| laravel::abort_with(500, format!("XLSX error: {e}")))?;
        sheet
            .write_number(
                row_idx,
                7,
                p.net_amount.to_string().parse::<f64>().unwrap_or(0.0),
            )
            .map_err(|e| laravel::abort_with(500, format!("XLSX error: {e}")))?;

        row_idx += 1;
    }

    workbook
        .save_to_buffer()
        .map_err(|e| laravel::abort_with(500, format!("XLSX save error: {e}")))
}

fn parse_csv_rows(bytes: &[u8]) -> laravel::Result<Vec<Vec<String>>> {
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .from_reader(Cursor::new(bytes));
    let mut rows = Vec::new();
    for rec in reader.records() {
        let record = rec.map_err(|e| laravel::abort_with(422, format!("Invalid CSV: {e}")))?;
        rows.push(record.iter().map(str::to_string).collect());
    }
    Ok(rows)
}

fn parse_xlsx_rows(bytes: &[u8]) -> laravel::Result<Vec<Vec<String>>> {
    let mut workbook = Xlsx::new(Cursor::new(bytes))
        .map_err(|e| laravel::abort_with(422, format!("Invalid XLSX file: {e}")))?;

    let first_sheet = workbook
        .sheet_names()
        .first()
        .cloned()
        .ok_or_else(|| laravel::abort_with(422, "XLSX workbook contains no sheets."))?;

    let range = workbook
        .worksheet_range(&first_sheet)
        .map_err(|e| laravel::abort_with(422, format!("Failed reading XLSX sheet: {e}")))?;

    let mut rows = Vec::new();
    for row in range.rows() {
        let cells: Vec<String> = row
            .iter()
            .map(|cell| match cell {
                Data::Empty => String::new(),
                Data::String(s) => s.clone(),
                Data::Float(f) => {
                    if (f.fract()).abs() < f64::EPSILON {
                        format!("{}", *f as i64)
                    } else {
                        f.to_string()
                    }
                }
                Data::Int(i) => i.to_string(),
                Data::Bool(b) => if *b { "1" } else { "0" }.to_string(),
                Data::DateTime(dt) => excel_serial_to_date(dt.as_f64())
                    .map(|d| d.to_string())
                    .unwrap_or_else(|| dt.to_string()),
                Data::DateTimeIso(s) => s.clone(),
                other => other.to_string(),
            })
            .collect();
        if cells.iter().any(|c| !c.trim().is_empty()) {
            rows.push(cells);
        }
    }

    Ok(rows)
}
