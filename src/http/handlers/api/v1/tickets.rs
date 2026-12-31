use std::collections::HashMap;

use laravel::model::update;
use laravel::prelude::*;
use laravel::queue;
use serde::Serialize;

use crate::jobs::SendWhatsAppNotificationJob;
use crate::models::{Customer, Package, Subscription, Ticket, TicketReply, User};

#[laravel::query]
pub struct MobileTicketFilters {
    pub search: Option<String>,
    pub status: Option<String>,
    pub priority: Option<String>,
    #[default = 1]
    #[validate(min_value(1))]
    pub page: u32,
}

#[laravel::input]
#[validate(authenticated)]
pub struct MobileUpdateTicketStatusInput {
    #[validate(required, one_of("open", "in_progress", "resolved", "closed"))]
    pub status: String,
    pub resolution_notes: Option<String>,
}

#[derive(Serialize)]
struct MobileTicketRow {
    id: i64,
    ticket_number: String,
    customer_id: i64,
    customer_name: String,
    customer_code: String,
    package_name: Option<String>,
    category: String,
    priority: String,
    subject: String,
    status: String,
    assigned_to_name: Option<String>,
    created_at: String,
    updated_at: String,
}

#[derive(Serialize)]
struct MobileReplyRow {
    id: i64,
    user_name: String,
    user_role: String,
    message: String,
    is_internal_note: bool,
    created_at: Option<String>,
}

pub async fn index(Query(filters): Query<MobileTicketFilters>) -> laravel::Result<Response> {
    let search = filters.search.unwrap_or_default().trim().to_string();
    let status_filter = filters.status.unwrap_or_default().trim().to_string();
    let priority_filter = filters.priority.unwrap_or_default().trim().to_string();

    let customers: HashMap<i64, Customer> = Customer::all().await?.into_iter().map(|c| (c.id, c)).collect();
    let subscriptions: HashMap<i64, Subscription> = Subscription::all().await?.into_iter().map(|s| (s.id, s)).collect();
    let packages: HashMap<i64, Package> = Package::all().await?.into_iter().map(|p| (p.id, p)).collect();
    let users: HashMap<i64, User> = User::all().await?.into_iter().map(|u| (u.id, u)).collect();

    let mut tickets = Ticket::query().order_by(Ticket::id.desc()).get().await?;
    if !status_filter.is_empty() && status_filter != "all" {
        tickets.retain(|t| t.status == status_filter);
    }
    if !priority_filter.is_empty() && priority_filter != "all" {
        tickets.retain(|t| t.priority == priority_filter);
    }
    if !search.is_empty() {
        let q = search.to_lowercase();
        tickets.retain(|t| {
            let cust = customers.get(&t.customer_id);
            t.ticket_number.to_lowercase().contains(&q)
                || t.subject.to_lowercase().contains(&q)
                || t.category.to_lowercase().contains(&q)
                || cust.is_some_and(|c| {
                    c.full_name.to_lowercase().contains(&q) || c.customer_code.to_lowercase().contains(&q)
                })
        });
    }

    let total = tickets.len();
    let per_page: usize = 25;
    let last_page = total.div_ceil(per_page).max(1);
    let page = (filters.page as usize).clamp(1, last_page);
    let start = (page - 1) * per_page;

    let rows: Vec<MobileTicketRow> = tickets
        .into_iter()
        .skip(start)
        .take(per_page)
        .map(|t| {
            let cust = customers.get(&t.customer_id);
            let pkg_name = t
                .subscription_id
                .and_then(|sid| subscriptions.get(&sid))
                .and_then(|s| packages.get(&s.package_id))
                .map(|p| p.name.clone());
            let assigned = t
                .assigned_to_user_id
                .and_then(|uid| users.get(&uid))
                .map(|u| u.name.clone());

            MobileTicketRow {
                id: t.id,
                ticket_number: t.ticket_number,
                customer_id: t.customer_id,
                customer_name: cust.map(|c| c.full_name.clone()).unwrap_or_else(|| "-".to_string()),
                customer_code: cust.map(|c| c.customer_code.clone()).unwrap_or_default(),
                package_name: pkg_name,
                category: t.category,
                priority: t.priority,
                subject: t.subject,
                status: t.status,
                assigned_to_name: assigned,
                created_at: t.created_at.to_string(),
                updated_at: t.updated_at.to_string(),
            }
        })
        .collect();

    Ok(Json(serde_json::json!({
        "tickets": rows,
        "pagination": {
            "total": total,
            "per_page": per_page,
            "current_page": page,
            "last_page": last_page,
        },
    }))
    .into_response())
}

pub async fn show(ticket: Ticket) -> laravel::Result<Response> {
    let customer = Customer::find_or_fail(ticket.customer_id).await?;
    let subscription = match ticket.subscription_id {
        Some(sid) => Subscription::find(sid).await?,
        None => None,
    };
    let package_name = match &subscription {
        Some(sub) => Package::find(sub.package_id).await?.map(|p| p.name),
        None => None,
    };
    let assigned_to_name = match ticket.assigned_to_user_id {
        Some(uid) => User::find(uid).await?.map(|u| u.name),
        None => None,
    };

    let users: HashMap<i64, User> = User::all().await?.into_iter().map(|u| (u.id, u)).collect();
    let replies: Vec<MobileReplyRow> = TicketReply::query()
        .filter(TicketReply::ticket_id.eq(ticket.id))
        .order_by(TicketReply::id.asc())
        .get()
        .await?
        .into_iter()
        .map(|r| {
            let user = users.get(&r.user_id);
            MobileReplyRow {
                id: r.id,
                user_name: user.map(|u| u.name.clone()).unwrap_or_else(|| "User".to_string()),
                user_role: user
                    .map(|u| u.role.as_str().to_string())
                    .unwrap_or_else(|| "customer".to_string()),
                message: r.message,
                is_internal_note: r.is_internal_note,
                created_at: r.created_at.map(|t| t.to_string()),
            }
        })
        .collect();

    Ok(Json(serde_json::json!({
        "ticket": {
            "id": ticket.id,
            "ticket_number": ticket.ticket_number,
            "subject": ticket.subject,
            "description": ticket.description,
            "category": ticket.category,
            "priority": ticket.priority,
            "status": ticket.status,
            "assigned_to_name": assigned_to_name,
            "resolution_notes": ticket.resolution_notes,
            "created_at": ticket.created_at.to_string(),
            "updated_at": ticket.updated_at.to_string(),
        },
        "customer": {
            "id": customer.id,
            "customer_code": customer.customer_code,
            "full_name": customer.full_name,
            "phone_whatsapp": customer.phone_whatsapp,
        },
        "package_name": package_name,
        "replies": replies,
    }))
    .into_response())
}

pub async fn update(
    mut ticket: Ticket,
    Valid(form): Valid<MobileUpdateTicketStatusInput>,
) -> laravel::Result<Response> {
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

    Ok(Json(serde_json::json!({
        "message": "Ticket status updated successfully.",
        "ticket": {
            "id": ticket.id,
            "status": ticket.status,
        }
    }))
    .into_response())
}
