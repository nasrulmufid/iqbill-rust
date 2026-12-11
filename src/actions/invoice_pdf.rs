use crate::models::{
    CompanySetting, Customer, Invoice, InvoiceStatus, Package, Payment, PaymentStatus, Subscription,
};

/// Pure-Rust A4 PDF 1.4 invoice renderer (Helvetica / Courier Type1) with zero external deps.
pub async fn render_invoice_pdf(invoice: &Invoice) -> laravel::Result<Vec<u8>> {
    let company = CompanySetting::current().await?;
    let customer = Customer::find_or_fail(invoice.customer_id).await?;
    let subscription = Subscription::find_or_fail(invoice.subscription_id).await?;
    let package = Package::find(subscription.package_id).await?;
    let payments = Payment::query()
        .filter(Payment::invoice_id.eq(invoice.id))
        .order_by(Payment::id.desc())
        .get()
        .await?;

    let paid_payment = payments
        .iter()
        .find(|p| p.status == PaymentStatus::Paid)
        .or_else(|| payments.first());

    let status_label = match invoice.status {
        InvoiceStatus::Paid => "STATUS: PAID",
        InvoiceStatus::Overdue => "OVERDUE",
        InvoiceStatus::Cancelled => "CANCELLED",
        InvoiceStatus::Unpaid => "UNPAID",
    };

    let mut ops: Vec<String> = Vec::new();

    // Header brand bar (slate-900)
    ops.push("0.059 0.090 0.165 rg 40 725 515 78 re f".to_string());
    let company_name = if company.company_name.trim().is_empty() {
        "IQ Bill"
    } else {
        company.company_name.trim()
    };
    ops.push(pdf_text(58.0, 774.0, &limit_text(company_name, 42), "F2", 17.0, [1.0, 1.0, 1.0]));

    let mut company_sub_parts = Vec::new();
    if let Some(p) = company.company_phone.as_deref().filter(|s| !s.trim().is_empty()) {
        company_sub_parts.push(p.trim());
    }
    if let Some(a) = company.company_address.as_deref().filter(|s| !s.trim().is_empty()) {
        company_sub_parts.push(a.trim());
    }
    let company_sub = company_sub_parts.join(" | ");
    if !company_sub.is_empty() {
        ops.push(pdf_text(
            58.0,
            754.0,
            &limit_text(&company_sub, 72),
            "F1",
            8.5,
            [0.78, 0.82, 0.90],
        ));
    }

    // Right side of header
    ops.push(pdf_text(425.0, 774.0, "INVOICE", "F2", 18.0, [1.0, 1.0, 1.0]));
    ops.push(pdf_text(
        425.0,
        756.0,
        &invoice.invoice_number,
        "F3",
        9.5,
        [0.85, 0.89, 0.98],
    ));

    match invoice.status {
        InvoiceStatus::Paid => {
            ops.push("0.063 0.725 0.506 rg 425 733 118 16 re f".to_string());
            ops.push(pdf_text(448.0, 738.0, status_label, "F2", 8.5, [1.0, 1.0, 1.0]));
        }
        InvoiceStatus::Overdue => {
            ops.push("0.882 0.114 0.282 rg 425 733 118 16 re f".to_string());
            ops.push(pdf_text(456.0, 738.0, status_label, "F2", 8.5, [1.0, 1.0, 1.0]));
        }
        _ => {
            ops.push("0.961 0.620 0.043 rg 425 733 118 16 re f".to_string());
            ops.push(pdf_text(458.0, 738.0, status_label, "F2", 8.5, [0.1, 0.1, 0.1]));
        }
    }

    // Bill To box
    ops.push("0.973 0.980 0.988 rg 40 595 250 112 re f".to_string());
    ops.push("0.886 0.910 0.941 RG 0.8 w 40 595 250 112 re S".to_string());
    ops.push(pdf_text(54.0, 690.0, "BILL TO", "F2", 8.0, [0.39, 0.45, 0.55]));
    ops.push(pdf_text(
        54.0,
        672.0,
        &limit_text(&customer.full_name, 34),
        "F2",
        11.0,
        [0.06, 0.09, 0.16],
    ));
    ops.push(pdf_text(54.0, 656.0, "Customer ID  :", "F1", 8.5, [0.39, 0.45, 0.55]));
    ops.push(pdf_text(118.0, 656.0, &customer.customer_code, "F3", 8.5, [0.15, 0.20, 0.28]));
    ops.push(pdf_text(54.0, 642.0, "WhatsApp     :", "F1", 8.5, [0.39, 0.45, 0.55]));
    ops.push(pdf_text(118.0, 642.0, &customer.phone_whatsapp, "F3", 8.5, [0.15, 0.20, 0.28]));
    ops.push(pdf_text(54.0, 628.0, "Address      :", "F1", 8.5, [0.39, 0.45, 0.55]));
    ops.push(pdf_text(
        118.0,
        628.0,
        &limit_text(&customer.installation_address, 32),
        "F1",
        8.5,
        [0.28, 0.33, 0.41],
    ));

    // Invoice Details box
    ops.push("0.973 0.980 0.988 rg 305 595 250 112 re f".to_string());
    ops.push("0.886 0.910 0.941 RG 0.8 w 305 595 250 112 re S".to_string());
    ops.push(pdf_text(
        319.0,
        690.0,
        "INVOICE & SERVICE DETAILS",
        "F2",
        8.0,
        [0.39, 0.45, 0.55],
    ));
    let issued_str = invoice
        .created_at
        .in_tz("Asia/Jakarta")
        .map(|z| z.strftime("%Y-%m-%d").to_string())
        .unwrap_or_else(|_| invoice.billing_period_start.to_string());
    ops.push(pdf_text(
        319.0,
        672.0,
        &format!("Issue Date     : {issued_str}"),
        "F1",
        9.0,
        [0.15, 0.20, 0.28],
    ));
    ops.push(pdf_text(
        319.0,
        656.0,
        &format!("Due Date       : {}", invoice.due_date),
        "F1",
        9.0,
        [0.15, 0.20, 0.28],
    ));
    ops.push(pdf_text(
        319.0,
        640.0,
        &format!(
            "Billing Period : {} - {}",
            invoice.billing_period_start, invoice.billing_period_end
        ),
        "F1",
        9.0,
        [0.15, 0.20, 0.28],
    ));
    ops.push(pdf_text(
        319.0,
        624.0,
        &format!("PPPoE Account  : {}", subscription.service_username),
        "F3",
        8.5,
        [0.15, 0.20, 0.28],
    ));
    let pkg_name = package
        .as_ref()
        .map(|p| format!("{} ({}M/{}M)", p.name, p.speed_download_mbps, p.speed_upload_mbps))
        .unwrap_or_else(|| "Internet Subscription".to_string());
    ops.push(pdf_text(
        319.0,
        608.0,
        &format!("Service Plan   : {}", limit_text(&pkg_name, 26)),
        "F1",
        9.0,
        [0.15, 0.20, 0.28],
    ));

    // Table Header
    ops.push("0.945 0.961 0.976 rg 40 545 515 26 re f".to_string());
    ops.push("0.800 0.835 0.882 RG 0.8 w 40 545 515 26 re S".to_string());
    ops.push(pdf_text(52.0, 554.0, "ITEM DESCRIPTION", "F2", 8.5, [0.28, 0.33, 0.41]));
    ops.push(pdf_text(335.0, 554.0, "DETAILS", "F2", 8.5, [0.28, 0.33, 0.41]));
    ops.push(pdf_text(465.0, 554.0, "AMOUNT", "F2", 8.5, [0.28, 0.33, 0.41]));

    let mut rows = vec![(
        limit_text(&pkg_name, 44),
        format!("{} - {}", invoice.billing_period_start, invoice.billing_period_end),
        format_idr(&invoice.subtotal.to_string()),
    )];

    let tax_f = invoice.tax_amount.to_string().parse::<f64>().unwrap_or(0.0);
    if tax_f > 0.0 {
        rows.push((
            "VAT / Tax".to_string(),
            "Value-Added Tax".to_string(),
            format_idr(&invoice.tax_amount.to_string()),
        ));
    }
    let fee_f = invoice
        .gateway_fee_charged
        .to_string()
        .parse::<f64>()
        .unwrap_or(0.0);
    if fee_f > 0.0 {
        rows.push((
            "Payment Gateway Fee".to_string(),
            "QRIS / Virtual Account".to_string(),
            format_idr(&invoice.gateway_fee_charged.to_string()),
        ));
    }

    let mut y = 515.0;
    for (desc, note, amount) in rows {
        ops.push(format!("0.91 0.93 0.96 RG 0.5 w 40 {y:.1} m 555 {y:.1} l S"));
        ops.push(pdf_text(52.0, y + 10.0, &desc, "F1", 9.5, [0.06, 0.09, 0.16]));
        ops.push(pdf_text(335.0, y + 10.0, &note, "F1", 8.5, [0.39, 0.45, 0.55]));
        ops.push(pdf_text(465.0, y + 10.0, &amount, "F2", 9.5, [0.06, 0.09, 0.16]));
        y -= 28.0;
    }

    // Total Bar
    let total_y = y - 16.0;
    ops.push(format!("0.945 0.961 0.976 rg 320 {total_y:.1} 235 28 re f"));
    ops.push(pdf_text(335.0, total_y + 10.0, "TOTAL DUE", "F2", 10.0, [0.06, 0.09, 0.16]));
    ops.push(pdf_text(
        455.0,
        total_y + 10.0,
        &format_idr(&invoice.total_amount.to_string()),
        "F2",
        11.0,
        [0.02, 0.47, 0.34],
    ));

    if let Some(p) = paid_payment {
        let pay_y = total_y - 36.0;
        ops.push(pdf_text(
            40.0,
            pay_y,
            &format!(
                "Latest Payment: {} | Channel: {} | Status: {:?}",
                p.payment_code, p.gateway, p.status
            ),
            "F1",
            8.5,
            [0.39, 0.45, 0.55],
        ));
    }

    ops.push(pdf_text(
        40.0,
        55.0,
        &format!("Generated by {company_name} Billing System. Thank you for your business."),
        "F1",
        8.0,
        [0.55, 0.60, 0.68],
    ));

    let stream = ops.join("\n");
    Ok(assemble_pdf(&stream))
}

fn pdf_text(x: f64, y: f64, text: &str, font: &str, size: f64, rgb: [f64; 3]) -> String {
    format!(
        "BT /{font} {size:.1} Tf {:.3} {:.3} {:.3} rg {x:.1} {y:.1} Td ({}) Tj ET",
        rgb[0],
        rgb[1],
        rgb[2],
        escape_pdf_text(text)
    )
}

fn escape_pdf_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        let safe = if ch.is_ascii() && !ch.is_ascii_control() {
            ch
        } else {
            ' '
        };
        match safe {
            '\\' => out.push_str("\\\\"),
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            c => out.push(c),
        }
    }
    out
}

fn limit_text(input: &str, max_chars: usize) -> String {
    let clean = input.replace(['\r', '\n'], " ");
    if clean.chars().count() <= max_chars {
        clean
    } else {
        let mut s: String = clean.chars().take(max_chars.saturating_sub(3)).collect();
        s.push_str("...");
        s
    }
}

fn format_idr(decimal_str: &str) -> String {
    let val = decimal_str.parse::<f64>().unwrap_or(0.0).round() as i64;
    let digits = val.abs().to_string();
    let mut grouped = String::new();
    for (idx, ch) in digits.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            grouped.push('.');
        }
        grouped.push(ch);
    }
    let formatted: String = grouped.chars().rev().collect();
    if val < 0 {
        format!("-Rp {formatted}")
    } else {
        format!("Rp {formatted}")
    }
}

fn assemble_pdf(content_stream: &str) -> Vec<u8> {
    let objects = vec![
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n".to_string(),
        "2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n".to_string(),
        "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 4 0 R /F2 5 0 R /F3 6 0 R >> >> /Contents 7 0 R >>\nendobj\n".to_string(),
        "4 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n".to_string(),
        "5 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold >>\nendobj\n".to_string(),
        "6 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Courier >>\nendobj\n".to_string(),
        format!(
            "7 0 obj\n<< /Length {} >>\nstream\n{content_stream}\nendstream\nendobj\n",
            content_stream.len()
        ),
    ];

    let mut pdf = String::from("%PDF-1.4\n");
    let mut offsets = vec![0usize];
    for obj in &objects {
        offsets.push(pdf.len());
        pdf.push_str(obj);
    }

    let xref_offset = pdf.len();
    pdf.push_str(&format!("xref\n0 {}\n", offsets.len()));
    pdf.push_str("0000000000 65535 f \n");
    for offset in offsets.iter().skip(1) {
        pdf.push_str(&format!("{offset:010} 00000 n \n"));
    }
    pdf.push_str(&format!(
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_offset}\n%%EOF\n",
        offsets.len()
    ));

    pdf.into_bytes()
}
