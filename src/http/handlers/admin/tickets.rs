use std::collections::HashMap;

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::models::{Customer, Package, Subscription, Ticket, TicketReply, User};

#[laravel::query]
pub struct AdminTicketFilters {
    pub search: Option<String>,
    pub status: Option<String>,
    pub priority: Option<String>,
    pub sort: Option<String>,
    pub dir: Option<String>,
    #[default = 1]
    #[validate(min_value(1))]
    pub page: u32,
}

#[derive(Serialize)]
struct TicketRow {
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
}

fn priority_rank(priority: &str) -> u8 {
    match priority {
        "low" => 1,
        "medium" => 2,
        "high" => 3,
        "urgent" => 4,
        _ => 0,
    }
}

pub async fn index(Query(filters): Query<AdminTicketFilters>) -> laravel::Result<Page> {
    let search = filters.search.unwrap_or_default().trim().to_string();
    let status_filter = filters.status.unwrap_or_default().trim().to_string();
    let priority_filter = filters.priority.unwrap_or_default().trim().to_string();
    let (sort_key, sort_dir) = crate::http::handlers::parse_sort(
        filters.sort.as_deref(),
        filters.dir.as_deref(),
        &["ticket_number", "customer_name", "priority", "status", "assigned_to"],
    );

    let customers: HashMap<i64, Customer> = Customer::all().await?.into_iter().map(|c| (c.id, c)).collect();
    let subscriptions: HashMap<i64, Subscription> = Subscription::all().await?.into_iter().map(|s| (s.id, s)).collect();
    let packages: HashMap<i64, Package> = Package::all().await?.into_iter().map(|p| (p.id, p)).collect();
    let users: HashMap<i64, User> = User::all().await?.into_iter().map(|u| (u.id, u)).collect();

    let mut tickets = Ticket::query().order_by(Ticket::id.desc()).get().await?;
    if !status_filter.is_empty() {
        tickets.retain(|t| t.status == status_filter);
    }
    if !priority_filter.is_empty() {
        tickets.retain(|t| t.priority == priority_filter);
    }
    if !search.is_empty() {
        let q = search.to_lowercase();
        tickets.retain(|t| {
            let cust = customers.get(&t.customer_id);
            let assigned = t
                .assigned_to_user_id
                .and_then(|uid| users.get(&uid))
                .map(|u| u.name.as_str())
                .unwrap_or("");
            t.ticket_number.to_lowercase().contains(&q)
                || t.subject.to_lowercase().contains(&q)
                || t.category.to_lowercase().contains(&q)
                || assigned.to_lowercase().contains(&q)
                || cust.is_some_and(|c| {
                    c.full_name.to_lowercase().contains(&q) || c.customer_code.to_lowercase().contains(&q)
                })
        });
    }

    if !sort_key.is_empty() {
        use crate::http::handlers::{apply_sort_dir, cmp_str_ci};
        tickets.sort_by(|a, b| {
            let ord = match sort_key.as_str() {
                "ticket_number" => cmp_str_ci(&a.ticket_number, &b.ticket_number),
                "customer_name" => {
                    let ca = customers
                        .get(&a.customer_id)
                        .map(|c| c.full_name.as_str())
                        .unwrap_or("");
                    let cb = customers
                        .get(&b.customer_id)
                        .map(|c| c.full_name.as_str())
                        .unwrap_or("");
                    cmp_str_ci(ca, cb)
                }
                "priority" => priority_rank(&a.priority).cmp(&priority_rank(&b.priority)),
                "status" => cmp_str_ci(&a.status, &b.status),
                "assigned_to" => {
                    let aa = a
                        .assigned_to_user_id
                        .and_then(|uid| users.get(&uid))
                        .map(|u| u.name.as_str())
                        .unwrap_or("");
                    let ab = b
                        .assigned_to_user_id
                        .and_then(|uid| users.get(&uid))
                        .map(|u| u.name.as_str())
                        .unwrap_or("");
                    cmp_str_ci(aa, ab)
                }
                _ => std::cmp::Ordering::Equal,
            };
            apply_sort_dir(ord, &sort_dir).then_with(|| b.id.cmp(&a.id))
        });
    }

    let total = tickets.len();
    let per_page: usize = 20;
    let last_page = total.div_ceil(per_page).max(1);
    let page = (filters.page as usize).clamp(1, last_page);
    let start = (page - 1) * per_page;

    let rows: Vec<TicketRow> = tickets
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

            TicketRow {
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
            }
        })
        .collect();

    Ok(inertia::render(
        "Admin/Tickets/Index",
        props! {
            tickets => rows,
            pagination => serde_json::json!({
                "total": total,
                "per_page": per_page,
                "current_page": page,
                "last_page": last_page,
            }),
            search => search,
            status => status_filter,
            priority => priority_filter,
            sort => sort_key,
            dir => sort_dir,
        },
    ))
}

#[derive(Serialize)]
struct ReplyRow {
    id: i64,
    user_name: String,
    user_role: String,
    message: String,
    is_internal_note: bool,
    created_at: Option<String>,
}

pub async fn show(ticket: Ticket) -> laravel::Result<Page> {
    let customer = Customer::find_or_fail(ticket.customer_id).await?;
    let subscription = match ticket.subscription_id {
        Some(sid) => Subscription::find(sid).await?,
        None => None,
    };
    let package_name = match &subscription {
        Some(sub) => Package::find(sub.package_id).await?.map(|p| p.name),
        None => None,
    };
    let assigned_to = match ticket.assigned_to_user_id {
        Some(uid) => User::find(uid).await?.map(|u| u.name),
        None => None,
    };

    let users: HashMap<i64, User> = User::all().await?.into_iter().map(|u| (u.id, u)).collect();

    let replies: Vec<ReplyRow> = TicketReply::query()
        .filter(TicketReply::ticket_id.eq(ticket.id))
        .order_by(TicketReply::id.asc())
        .get()
        .await?
        .into_iter()
        .map(|r| {
            let author = users.get(&r.user_id);
            ReplyRow {
                id: r.id,
                user_name: author.map(|u| u.name.clone()).unwrap_or_else(|| "User".to_string()),
                user_role: author
                    .map(|u| u.role.as_str().to_string())
                    .unwrap_or_else(|| "customer".to_string()),
                message: r.message,
                is_internal_note: r.is_internal_note,
                created_at: r.created_at.map(|t| t.to_string()),
            }
        })
        .collect();

    Ok(inertia::render(
        "Admin/Tickets/Show",
        props! {
            ticket => serde_json::json!({
                "id": ticket.id,
                "ticket_number": ticket.ticket_number,
                "category": ticket.category,
                "priority": ticket.priority,
                "subject": ticket.subject,
                "description": ticket.description,
                "status": ticket.status,
                "resolution_notes": ticket.resolution_notes,
                "assigned_to_name": assigned_to,
                "resolved_at": ticket.resolved_at.map(|t| t.to_string()),
                "closed_at": ticket.closed_at.map(|t| t.to_string()),
                "created_at": ticket.created_at.to_string(),
            }),
            customer => serde_json::json!({
                "id": customer.id,
                "customer_code": customer.customer_code,
                "full_name": customer.full_name,
                "phone_whatsapp": customer.phone_whatsapp,
            }),
            service => subscription.map(|s| serde_json::json!({
                "service_username": s.service_username,
                "package_name": package_name,
            })),
            replies,
        },
    ))
}
