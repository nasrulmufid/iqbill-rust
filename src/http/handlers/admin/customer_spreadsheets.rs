use laravel::http::{Download, UploadedFile};
use laravel::inertia;
use laravel::prelude::*;

use crate::actions::{billing, spreadsheets};
use crate::http::handlers::admin::customers;

#[laravel::input]
#[validate(authenticated)]
pub struct ImportCustomersForm {
    #[validate(required, extensions("xlsx", "csv"), max_kilobytes(5120))]
    pub file: UploadedFile,
}

pub async fn export() -> laravel::Result<Download> {
    let bytes = spreadsheets::export_customers_xlsx().await?;
    let today = billing::today_jakarta();
    let filename = format!(
        "customers-{:04}{:02}{:02}.xlsx",
        today.year(),
        today.month(),
        today.day()
    );

    Ok(Download::new(filename, bytes))
}

pub async fn template() -> laravel::Result<Download> {
    let bytes = spreadsheets::customer_template_xlsx().await?;
    Ok(Download::new("customer-import-template.xlsx", bytes))
}

pub async fn import(Valid(form): Valid<ImportCustomersForm>) -> laravel::Result<Redirect> {
    let ext = form
        .file
        .client_extension()
        .unwrap_or("xlsx")
        .to_lowercase();
    let bytes = form.file.bytes().await?;
    let result = spreadsheets::import_customers(&ext, &bytes).await?;

    let mut parts = vec![
        format!("{} created", result.imported),
        format!("{} updated", result.updated),
    ];
    if result.isolated > 0 {
        parts.push(format!("{} isolated", result.isolated));
    }
    if result.invoices_created > 0 {
        parts.push(format!("{} invoice(s) issued", result.invoices_created));
    }
    if result.failed > 0 {
        parts.push(format!("{} failed", result.failed));
    }
    let summary = parts.join(", ");

    let mut report = result.clone();
    report.failures.truncate(200);
    report.errors.truncate(200);
    inertia::flash("import_report", &report)?;

    if result.failed == 0 && result.errors.is_empty() {
        inertia::flash("toast", format!("Import completed: {summary}."))?;
    } else if result.imported == 0 && result.updated == 0 {
        let preview = result
            .errors
            .first()
            .cloned()
            .unwrap_or_else(|| "All rows failed validation.".to_string());
        inertia::flash("error", format!("Import failed ({summary}): {preview}"))?;
    } else {
        inertia::flash(
            "toast",
            format!(
                "Import finished with {} failed row(s) ({summary}). Review the validation report below.",
                result.failed
            ),
        )?;
    }

    Ok(redirect!(customers::index))
}
