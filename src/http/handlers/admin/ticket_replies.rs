use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::model::{create, update};
use laravel::prelude::*;

use crate::models::{Ticket, TicketReply, User};

#[laravel::input]
#[validate(authenticated)]
pub struct AdminTicketReplyForm {
    #[validate(required, max_length(2000))]
    pub message: String,
    #[serde(default)]
    pub is_internal_note: bool,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    mut ticket: Ticket,
    Valid(form): Valid<AdminTicketReplyForm>,
) -> laravel::Result<Redirect> {
    create!(TicketReply {
        ticket_id: ticket.id,
        user_id: user.id,
        message: form.message.trim(),
        is_internal_note: form.is_internal_note,
        created_at: Some(laravel::now()),
    })
    .await?;

    if ticket.status == "open" && !form.is_internal_note {
        update!(ticket {
            status: "in_progress",
        })
        .await?;
    }

    inertia::flash("toast", "Ticket reply sent successfully.")?;
    Ok(Redirect::back())
}
