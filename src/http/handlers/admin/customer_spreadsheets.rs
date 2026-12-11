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

    if result.errors.is_empty() {
        inertia::flash(
            "toast",
            format!(
                "Import completed: {} created, {} updated.",
                result.imported, result.updated
            ),
        )?;
    } else {
        let preview = result.errors.into_iter().take(3).collect::<Vec<_>>().join(" | ");
        inertia::flash(
            "toast",
            format!(
                "Import finished with warnings ({} created, {} updated): {}",
                result.imported, result.updated, preview
            ),
        )?;
    }

    Ok(redirect!(customers::index))
}
