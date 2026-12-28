use std::collections::HashMap;

use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::actions::billing;
use crate::models::{Customer, Package, Subscription, Ticket, TicketPolicy, TicketReply, User};

#[laravel::query]
pub struct PortalTicketFilters {
    pub search: Option<String>,
    pub status: Option<String>,
    pub category: Option<String>,
    pub sort: Option<String>,
    pub dir: Option<String>,
    #[default = 1]
    #[validate(min_value(1))]
    pub page: u32,
}

#[laravel::input]
#[validate(authenticated)]
pub struct StorePortalTicketForm {
    pub subscription_id: Option<i64>,
    #[validate(required, one_of("gangguan", "pemasangan", "tagihan", "lainnya"))]
    pub category: String,
    #[validate(required, one_of("low", "medium", "high", "urgent"))]
    pub priority: String,
    #[validate(required, max_length(180))]
    pub subject: String,
    #[validate(required, max_length(3000))]
    pub description: String,
}

#[derive(Serialize)]
struct PortalTicketRow {
    id: i64,
    ticket_number: String,
    category: String,
    priority: String,
    subject: String,
    status: String,
    package_name: Option<String>,
    assigned_to_name: Option<String>,
    created_at: String,
}

#[derive(Serialize)]
struct PortalSubOption {
    id: i64,
    label: String,
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<PortalTicketFilters>,
) -> laravel::Result<Page> {
    let search = filters.search.unwrap_or_default().trim().to_string();
    let status_filter = filters.status.unwrap_or_default().trim().to_string();
    let category_filter = filters.category.unwrap_or_default().trim().to_string();
    let (sort_key, sort_dir) = crate::http::handlers::parse_sort(
        filters.sort.as_deref(),
        filters.dir.as_deref(),
        &["ticket_number", "category", "status", "created_at"],
    );

    let customer = Customer::query().filter(Customer::user_id.eq(user.id)).first().await?;

    let packages: HashMap<i64, Package> = Package::all().await?.into_iter().map(|p| (p.id, p)).collect();
    let users: HashMap<i64, User> = User::all().await?.into_iter().map(|u| (u.id, u)).collect();

    let (rows, total, page, last_page, sub_options) = if let Some(ref cust) = customer {
        let subs = Subscription::query()
            .filter(Subscription::customer_id.eq(cust.id))
            .get()
            .await?;
        let sub_map: HashMap<i64, &Subscription> = subs.iter().map(|s| (s.id, s)).collect();

        let mut tickets = Ticket::query()
            .filter(Ticket::customer_id.eq(cust.id))
            .order_by(Ticket::id.desc())
            .get()
            .await?;

        if !status_filter.is_empty() {
            tickets.retain(|t| t.status == status_filter);
        }
        if !category_filter.is_empty() {
            tickets.retain(|t| t.category == category_filter);
        }
        if !search.is_empty() {
            let q = search.to_lowercase();
            tickets.retain(|t| {
                t.ticket_number.to_lowercase().contains(&q)
                    || t.subject.to_lowercase().contains(&q)
                    || t.category.to_lowercase().contains(&q)
            });
        }

        if !sort_key.is_empty() {
            use crate::http::handlers::{apply_sort_dir, cmp_str_ci};
            tickets.sort_by(|a, b| {
                let ord = match sort_key.as_str() {
                    "ticket_number" => cmp_str_ci(&a.ticket_number, &b.ticket_number),
                    "category" => cmp_str_ci(&a.category, &b.category),
                    "status" => cmp_str_ci(&a.status, &b.status),
                    "created_at" => a.created_at.cmp(&b.created_at),
                    _ => std::cmp::Ordering::Equal,
                };
                apply_sort_dir(ord, &sort_dir).then_with(|| b.id.cmp(&a.id))
            });
        }

        let total = tickets.len();
        let per_page: usize = 15;
        let last_page = total.div_ceil(per_page).max(1);
        let page = (filters.page as usize).clamp(1, last_page);
        let start = (page - 1) * per_page;

        let rows: Vec<PortalTicketRow> = tickets
            .into_iter()
            .skip(start)
            .take(per_page)
            .map(|t| {
                let pkg_name = t
                    .subscription_id
                    .and_then(|sid| sub_map.get(&sid))
                    .and_then(|s| packages.get(&s.package_id))
                    .map(|p| p.name.clone());
                let assigned = t
                    .assigned_to_user_id
                    .and_then(|uid| users.get(&uid))
                    .map(|u| u.name.clone());

                PortalTicketRow {
                    id: t.id,
                    ticket_number: t.ticket_number,
                    category: t.category,
                    priority: t.priority,
                    subject: t.subject,
                    status: t.status,
                    package_name: pkg_name,
                    assigned_to_name: assigned,
                    created_at: t.created_at.to_string(),
                }
            })
            .collect();

        let opts: Vec<PortalSubOption> = subs
            .iter()
            .map(|s| {
                let pkg = packages
                    .get(&s.package_id)
                    .map(|p| p.name.as_str())
                    .unwrap_or("Internet");
                PortalSubOption {
                    id: s.id,
                    label: format!("{} — {pkg}", s.service_username),
                }
            })
            .collect();

        (rows, total, page, last_page, opts)
    } else {
        (Vec::new(), 0, 1, 1, Vec::new())
    };

    Ok(inertia::render(
        "Portal/Tickets/Index",
        props! {
            tickets => rows,
            subscriptions => sub_options,
            has_customer => customer.is_some(),
            pagination => serde_json::json!({
                "total": total,
                "per_page": 15,
                "current_page": page,
                "last_page": last_page,
            }),
            search => search,
            status => status_filter,
            category => category_filter,
            sort => sort_key,
            dir => sort_dir,
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<StorePortalTicketForm>,
) -> laravel::Result<Redirect> {
    let Some(customer) = Customer::query().filter(Customer::user_id.eq(user.id)).first().await? else {
        inertia::flash("error", "Your account is not linked to a customer profile.")?;
        return Ok(redirect!(index));
    };

    if let Some(sub_id) = form.subscription_id {
        let owns_sub = Subscription::query()
            .filter(Subscription::id.eq(sub_id) & Subscription::customer_id.eq(customer.id))
            .exists()
            .await?;
        laravel::abort_unless(owns_sub, 403)?;
    }

    let today = billing::today_jakarta();
    let tmp_num = format!("TKT-TMP-{}", laravel::str::random(8));

    let mut ticket = create!(Ticket {
        ticket_number: tmp_num,
        customer_id: customer.id,
        subscription_id: form.subscription_id,
        category: form.category.as_str(),
        priority: form.priority.as_str(),
        subject: form.subject.trim(),
        description: form.description.trim(),
        status: "open",
        assigned_to_user_id: None::<i64>,
        resolution_notes: None::<String>,
        resolved_at: None::<Timestamp>,
        closed_at: None::<Timestamp>,
    })
    .await?;

    let final_number = format!("TKT-{:04}{:02}-{:04}", today.year(), today.month(), ticket.id);
    update!(ticket {
        ticket_number: final_number.clone(),
    })
    .await?;

    inertia::flash(
        "toast",
        format!("Ticket {final_number} created successfully. Our support team will follow up shortly."),
    )?;
    Ok(redirect!(show, &ticket))
}

#[derive(Serialize)]
struct PublicReplyRow {
    id: i64,
    user_name: String,
    is_staff: bool,
    message: String,
    created_at: Option<String>,
}

pub async fn show(Authenticated(user): Authenticated<User>, ticket: Ticket) -> laravel::Result<Page> {
    user.authorize(TicketPolicy::view, &ticket).await?;

    let subscription = match ticket.subscription_id {
        Some(sid) => Subscription::find(sid).await?,
        None => None,
    };
    let package_name = match &subscription {
        Some(s) => Package::find(s.package_id).await?.map(|p| p.name),
        None => None,
    };
    let assigned_to = match ticket.assigned_to_user_id {
        Some(uid) => User::find(uid).await?.map(|u| u.name),
        None => None,
    };

    let users: HashMap<i64, User> = User::all().await?.into_iter().map(|u| (u.id, u)).collect();

    // Hide internal staff notes from customers
    let replies: Vec<PublicReplyRow> = TicketReply::query()
        .filter(TicketReply::ticket_id.eq(ticket.id) & TicketReply::is_internal_note.eq(false))
        .order_by(TicketReply::id.asc())
        .get()
        .await?
        .into_iter()
        .map(|r| {
            let author = users.get(&r.user_id);
            PublicReplyRow {
                id: r.id,
                user_name: author.map(|u| u.name.clone()).unwrap_or_else(|| "Support".to_string()),
                is_staff: author.is_some_and(|u| u.role.is_staff()),
                message: r.message,
                created_at: r.created_at.map(|t| t.to_string()),
            }
        })
        .collect();

    Ok(inertia::render(
        "Portal/Tickets/Show",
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
                "created_at": ticket.created_at.to_string(),
            }),
            service => subscription.map(|s| serde_json::json!({
                "service_username": s.service_username,
                "package_name": package_name,
            })),
            replies,
        },
    ))
}
