use laravel::inertia;
use laravel::prelude::*;

use crate::models::{Invoice, InvoiceStatus};
use crate::services::sumopod::{self, SyncOutcome};

pub async fn store(invoice: Invoice) -> laravel::Result<Redirect> {
    if matches!(invoice.status, InvoiceStatus::Paid | InvoiceStatus::Cancelled) {
        inertia::flash("toast", "Invoice is already finalized.")?;
        return Ok(Redirect::back());
    }

    let report = sumopod::reset_invoice_pending_payments(&invoice).await?;
    match report.outcome {
        SyncOutcome::Paid => {
            inertia::flash(
                "toast",
                "Sumopod confirmed this payment is already PAID — invoice has been settled instead of reset.",
            )?;
        }
        SyncOutcome::Cancelled => {
            inertia::flash(
                "toast",
                "Pending QRIS session marked CANCELLED. Opening Smart Pay Link will now generate a fresh active QRIS link.",
            )?;
        }
        SyncOutcome::Expired => {
            inertia::flash(
                "toast",
                "Pending QRIS session synced as EXPIRED. Opening Smart Pay Link will generate a fresh QRIS link.",
            )?;
        }
        SyncOutcome::Failed => {
            inertia::flash(
                "toast",
                "Pending QRIS session synced as FAILED. Opening Smart Pay Link will generate a fresh QRIS link.",
            )?;
        }
        SyncOutcome::Unchanged => {
            inertia::flash(
                "toast",
                "No pending Sumopod QRIS attempt to reset on this invoice.",
            )?;
        }
    }

    Ok(Redirect::back())
}
