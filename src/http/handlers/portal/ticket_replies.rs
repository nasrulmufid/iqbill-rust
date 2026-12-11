use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::model::create;
use laravel::prelude::*;

use crate::models::{Ticket, TicketPolicy, TicketReply, User};

#[laravel::input]
#[validate(authenticated)]
pub struct PortalTicketReplyForm {
    #[validate(required, max_length(2000))]
    pub message: String,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    ticket: Ticket,
    Valid(form): Valid<PortalTicketReplyForm>,
) -> laravel::Result<Redirect> {
    user.authorize(TicketPolicy::reply, &ticket).await?;

    create!(TicketReply {
        ticket_id: ticket.id,
        user_id: user.id,
        message: form.message.trim(),
        is_internal_note: false,
        created_at: Some(laravel::now()),
    })
    .await?;

    inertia::flash("toast", "Reply sent successfully.")?;
    Ok(Redirect::back())
}
