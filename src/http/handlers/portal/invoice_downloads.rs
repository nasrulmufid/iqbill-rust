use laravel::auth::Authenticated;
use laravel::http::Download;
use laravel::prelude::*;

use crate::actions::invoice_pdf;
use crate::models::{Invoice, InvoicePolicy, User};

pub async fn show(
    Authenticated(user): Authenticated<User>,
    invoice: Invoice,
) -> laravel::Result<Response> {
    user.authorize(InvoicePolicy::view, &invoice).await?;

    let pdf_bytes = invoice_pdf::render_invoice_pdf(&invoice).await?;
    let safe_number: String = invoice
        .invoice_number
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '-'
            }
        })
        .collect();
    let filename = format!(
        "Invoice-{}.pdf",
        if safe_number.is_empty() {
            "invoice"
        } else {
            &safe_number
        }
    );

    Ok(Download::new(filename, pdf_bytes)
        .into_response()
        .with_header("cache-control", "private, max-age=0, must-revalidate"))
}
