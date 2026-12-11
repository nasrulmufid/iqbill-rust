use std::collections::HashMap;
use std::io::Cursor;

use calamine::{Data, Reader, Xlsx};
use laravel::model::{create, update};
use laravel::numeric::Decimal;
use laravel::time::{Timestamp, civil::Date};
use rust_xlsxwriter::Workbook;

use crate::actions::billing::{
    default_portal_username, generate_unique_customer_code, normalize_whatsapp_phone, today_jakarta,
};
use crate::models::{
    Customer, Invoice, MikrotikRouter, Package, Payment, PaymentStatus, Subscription,
    SubscriptionStatus, User, UserRole,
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

pub struct ImportResult {
    pub imported: usize,
    pub updated: usize,
    pub errors: Vec<String>,
}

pub async fn import_customers(ext: &str, bytes: &[u8]) -> laravel::Result<ImportResult> {
    let rows = if ext.eq_ignore_ascii_case("csv") {
        parse_csv_rows(bytes)?
    } else {
        parse_xlsx_rows(bytes)?
    };

    if rows.len() < 2 {
        return Ok(ImportResult {
            imported: 0,
            updated: 0,
            errors: vec!["File is empty or contains header row only.".to_string()],
        });
    }

    if rows.len() - 1 > MAX_IMPORT_ROWS {
        return Ok(ImportResult {
            imported: 0,
            updated: 0,
            errors: vec![format!("Import exceeds maximum of {MAX_IMPORT_ROWS} rows.")],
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

    let mut imported = 0usize;
    let mut updated = 0usize;
    let mut errors = Vec::new();
    let today = today_jakarta();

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
        if full_name.is_empty() || raw_phone.is_empty() {
            errors.push(format!("Row {line_no}: full_name and phone_whatsapp are required."));
            continue;
        }

        let phone = normalize_whatsapp_phone(&raw_phone);
        let phone = if phone.is_empty() { raw_phone } else { phone };
        let email = {
            let e = get("email").to_lowercase();
            if e.is_empty() { None } else { Some(e) }
        };
        let address = if address.is_empty() {
            "-".to_string()
        } else {
            address
        };

        let code_raw = {
            let v = get("customer_code");
            if v.is_empty() { get("kode_pelanggan") } else { v }
        };
        let code = if code_raw.is_empty() {
            generate_unique_customer_code().await?
        } else {
            code_raw
        };

        let customer = if let Some(mut existing) = Customer::query()
            .filter(Customer::customer_code.eq(&code))
            .first()
            .await?
        {
            update!(existing {
                full_name: full_name.as_str(),
                phone_whatsapp: phone.as_str(),
                email: email.clone(),
                installation_address: address.as_str(),
            })
            .await?;
            updated += 1;
            existing
        } else {
            let portal_username = default_portal_username(&code);
            let user_id = if !User::query()
                .filter(User::username.eq(&portal_username))
                .exists()
                .await?
            {
                let random_pw = random_import_password(&code, line_no);
                let u = create!(User {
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
                .await?;
                Some(u.id)
            } else {
                None
            };

            let created = create!(Customer {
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
            .await?;
            imported += 1;
            created
        };

        let pkg_code = get("package_code").to_uppercase();
        let router_name = get("router_name").to_lowercase();
        let svc_user = get("service_username");
        if !pkg_code.is_empty() && !router_name.is_empty() && !svc_user.is_empty() {
            let Some(pkg) = packages_by_code.get(&pkg_code) else {
                errors.push(format!("Row {line_no}: package '{pkg_code}' not found."));
                continue;
            };
            let Some(router) = routers_by_name.get(&router_name) else {
                errors.push(format!("Row {line_no}: router '{router_name}' not found."));
                continue;
            };

            let billing_day = get("billing_day")
                .parse::<i16>()
                .unwrap_or(i16::from(today.day()))
                .clamp(1, 28);
            let isolir_day = get("isolir_day")
                .parse::<i16>()
                .unwrap_or(billing_day)
                .clamp(1, 28);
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

            if !Subscription::query()
                .filter(Subscription::service_username.eq(&svc_user))
                .exists()
                .await?
            {
                let _ = create!(Subscription {
                    customer_id: customer.id,
                    package_id: pkg.id,
                    mikrotik_router_id: router.id,
                    service_username: svc_user,
                    service_password_encrypted: svc_pass.as_str(),
                    static_ip_address: None::<String>,
                    isolir_profile_name: None::<String>,
                    billing_day,
                    isolir_day: Some(isolir_day),
                    auto_isolate,
                    next_billing_date: today,
                    status: SubscriptionStatus::Active,
                    activated_at: Some(laravel::now()),
                    isolated_at: None::<Timestamp>,
                    mikrotik_sync_status: "pending",
                    mikrotik_pending_action: Some("sync_secret".to_string()),
                    mikrotik_pending_notify: false,
                    mikrotik_pending_invoice_id: None::<i64>,
                    mikrotik_sync_attempts: 0,
                    mikrotik_last_sync_error: None::<String>,
                    mikrotik_last_synced_at: None::<Timestamp>,
                })
                .await;
            }
        }
    }

    Ok(ImportResult {
        imported,
        updated,
        errors,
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
                other => other.to_string(),
            })
            .collect();
        if cells.iter().any(|c| !c.trim().is_empty()) {
            rows.push(cells);
        }
    }

    Ok(rows)
}
