use laravel::auth::Authenticated;
use laravel::model::{create, update};
use laravel::prelude::*;

use crate::models::{Ticket, TicketReply, User};

#[laravel::input]
#[validate(authenticated)]
pub struct MobileTicketReplyInput {
    #[validate(required, max_length(2000))]
    pub message: String,
    #[serde(default)]
    pub is_internal_note: bool,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    mut ticket: Ticket,
    Valid(form): Valid<MobileTicketReplyInput>,
) -> laravel::Result<Response> {
    let reply = create!(TicketReply {
        ticket_id: ticket.id,
        user_id: user.id,
        message: form.message.trim(),
        is_internal_note: form.is_internal_note,
        created_at: Some(laravel::now()),
    })
    .await?;

    if ticket.status == "open" && !form.is_internal_note {
        update!(ticket { status: "in_progress" }).await?;
    }

    Ok(Json(serde_json::json!({
        "message": "Ticket reply sent successfully.",
        "reply": {
            "id": reply.id,
            "user_name": user.name,
            "user_role": user.role.as_str(),
            "message": reply.message,
            "is_internal_note": reply.is_internal_note,
            "created_at": reply.created_at.map(|t| t.to_string()),
        },
        "ticket_status": ticket.status,
    }))
    .with_status(201))
}
