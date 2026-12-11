use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;
use laravel::queue;

use crate::jobs::SendWhatsAppNotificationJob;
use crate::models::Ticket;

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateTicketStatusForm {
    #[validate(required, one_of("open", "in_progress", "resolved", "closed"))]
    pub status: String,
    pub resolution_notes: Option<String>,
}

pub async fn update(
    mut ticket: Ticket,
    Valid(form): Valid<UpdateTicketStatusForm>,
) -> laravel::Result<Redirect> {
    let notes = form
        .resolution_notes
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| ticket.resolution_notes.clone());

    let resolved_at = if form.status == "resolved" && ticket.resolved_at.is_none() {
        Some(laravel::now().timestamp())
    } else {
        ticket.resolved_at
    };

    let closed_at = if form.status == "closed" && ticket.closed_at.is_none() {
        Some(laravel::now().timestamp())
    } else {
        ticket.closed_at
    };

    update!(ticket {
        status: form.status.as_str(),
        resolution_notes: notes,
        resolved_at,
        closed_at,
    })
    .await?;

    if matches!(form.status.as_str(), "resolved" | "closed") {
        let _ = queue::dispatch(SendWhatsAppNotificationJob {
            customer_id: ticket.customer_id,
            template_key: "ticket_updated".to_string(),
            invoice_id: None,
        })
        .await;
    }

    inertia::flash("toast", "Ticket status updated successfully.")?;
    Ok(Redirect::back())
}
