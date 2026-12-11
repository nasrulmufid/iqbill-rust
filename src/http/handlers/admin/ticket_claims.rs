use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::model::{create, update};
use laravel::prelude::*;

use crate::models::{Ticket, TicketReply, User};

pub async fn store(
    Authenticated(user): Authenticated<User>,
    mut ticket: Ticket,
) -> laravel::Result<Redirect> {
    let next_status = if ticket.status == "open" {
        "in_progress".to_string()
    } else {
        ticket.status.clone()
    };

    update!(ticket {
        assigned_to_user_id: Some(user.id),
        status: next_status,
    })
    .await?;

    create!(TicketReply {
        ticket_id: ticket.id,
        user_id: user.id,
        message: format!("Ticket claimed by {} for handling.", user.name),
        is_internal_note: true,
        created_at: Some(laravel::now()),
    })
    .await?;

    inertia::flash(
        "toast",
        format!("Ticket {} claimed successfully.", ticket.ticket_number),
    )?;
    Ok(Redirect::back())
}
