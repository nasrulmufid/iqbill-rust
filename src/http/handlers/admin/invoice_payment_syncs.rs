use laravel::inertia;
use laravel::prelude::*;

use crate::models::{Invoice, InvoiceStatus};
use crate::services::sumopod::{self, SyncOutcome};

pub async fn store(invoice: Invoice) -> laravel::Result<Redirect> {
    if matches!(invoice.status, InvoiceStatus::Paid | InvoiceStatus::Cancelled) {
        inertia::flash("toast", "Invoice is already finalized.")?;
        return Ok(Redirect::back());
    }

    match sumopod::sync_invoice_pending_payments(&invoice).await? {
        SyncOutcome::Paid => {
            inertia::flash(
                "toast",
                "Sumopod payment confirmed PAID and invoice settled.",
            )?;
        }
        SyncOutcome::Cancelled => {
            inertia::flash(
                "toast",
                "Sumopod transaction synced as CANCELLED. Invoice remains payable and Smart Pay Link will generate a fresh QRIS.",
            )?;
        }
        SyncOutcome::Expired => {
            inertia::flash(
                "toast",
                "Sumopod transaction synced as EXPIRED. Smart Pay Link will generate a fresh QRIS.",
            )?;
        }
        SyncOutcome::Failed => {
            inertia::flash(
                "toast",
                "Sumopod transaction synced as FAILED. Smart Pay Link will generate a fresh QRIS.",
            )?;
        }
        SyncOutcome::Unchanged => {
            inertia::flash(
                "toast",
                "No status change detected from Sumopod (still pending or no active gateway attempt).",
            )?;
        }
    }

    Ok(Redirect::back())
}
