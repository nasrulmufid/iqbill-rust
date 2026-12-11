use std::collections::{HashMap, HashSet};

use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::models::{
    CompanySetting, Customer, Invoice, InvoiceStatus, MikrotikRouter, NotificationTemplate,
    Package, Subscription, User, WhatsappBroadcast, WhatsappNotificationLog,
};
use crate::services::gowa::{self, BroadcastOptions};

#[laravel::input]
#[validate(authenticated)]
pub struct SendBroadcastForm {
    pub title: Option<String>,
    #[validate(
        required,
        one_of(
            "all",
            "active",
            "isolated",
            "unpaid_invoice",
            "pending_installation",
            "suspended",
            "manual"
        )
    )]
    pub target_segment: String,
    #[validate(required, max_length(3000))]
    pub message_body: String,
    #[serde(default)]
    pub customer_ids: Vec<i64>,
    pub router_id: Option<i64>,
    pub package_id: Option<i64>,
}

#[derive(Serialize)]
struct BroadcastRow {
    id: i64,
    title: Option<String>,
    target_segment: String,
    total_recipients: i32,
    sent_count: i32,
    failed_count: i32,
    status: String,
    created_at: String,
}

#[derive(Serialize)]
struct RecipientCandidate {
    id: i64,
    customer_code: String,
    full_name: String,
    phone_whatsapp: String,
    status: String,
    router_id: Option<i64>,
    package_id: Option<i64>,
    package_name: Option<String>,
    has_unpaid: bool,
}

#[derive(Serialize)]
pub struct DeliveryLogRow {
    id: i64,
    customer_name: String,
    recipient_phone: String,
    delivery_status: String,
    gateway_response: Option<String>,
    created_at: Option<String>,
}

pub async fn index() -> laravel::Result<Page> {
    let settings = CompanySetting::current().await?;
    let gowa_configured = settings
        .wa_gateway_url
        .as_deref()
        .is_some_and(|u| !u.trim().is_empty());

    let broadcasts: Vec<BroadcastRow> = WhatsappBroadcast::query()
        .order_by(WhatsappBroadcast::id.desc())
        .limit(30)
        .get()
        .await?
        .into_iter()
        .map(|b| BroadcastRow {
            id: b.id,
            title: b.title,
            target_segment: b.target_segment,
            total_recipients: b.total_recipients,
            sent_count: b.sent_count,
            failed_count: b.failed_count,
            status: b.status,
            created_at: b.created_at.to_string(),
        })
        .collect();

    let routers = MikrotikRouter::query()
        .order_by(MikrotikRouter::name.asc())
        .get()
        .await?
        .into_iter()
        .map(|r| serde_json::json!({ "id": r.id, "name": r.name }))
        .collect::<Vec<_>>();

    let pkg_list = Package::query().order_by(Package::name.asc()).get().await?;
    let pkg_map: HashMap<i64, String> = pkg_list.iter().map(|p| (p.id, p.name.clone())).collect();
    let packages = pkg_list
        .into_iter()
        .map(|p| serde_json::json!({ "id": p.id, "name": p.name }))
        .collect::<Vec<_>>();

    let templates = NotificationTemplate::query()
        .order_by(NotificationTemplate::id.asc())
        .get()
        .await?
        .into_iter()
        .map(|t| serde_json::json!({ "key": t.key, "label": t.label, "body_template": t.body_template }))
        .collect::<Vec<_>>();

    let subs = Subscription::all().await?;
    let mut sub_by_cust: HashMap<i64, Subscription> = HashMap::new();
    for s in subs {
        sub_by_cust.entry(s.customer_id).or_insert(s);
    }
    let unpaid_custs: HashSet<i64> = Invoice::query()
        .filter(
            Invoice::status.eq(InvoiceStatus::Unpaid) | Invoice::status.eq(InvoiceStatus::Overdue),
        )
        .get()
        .await?
        .into_iter()
        .map(|i| i.customer_id)
        .collect();

    let customers: Vec<RecipientCandidate> = Customer::query()
        .order_by(Customer::full_name.asc())
        .get()
        .await?
        .into_iter()
        .map(|c| {
            let sub = sub_by_cust.get(&c.id);
            let status_str = sub
                .map(|s| {
                    serde_json::to_string(&s.status)
                        .unwrap_or_else(|_| "\"active\"".to_string())
                        .trim_matches('"')
                        .to_string()
                })
                .unwrap_or_else(|| "none".to_string());
            RecipientCandidate {
                id: c.id,
                customer_code: c.customer_code,
                full_name: c.full_name,
                phone_whatsapp: c.phone_whatsapp,
                status: status_str,
                router_id: sub.map(|s| s.mikrotik_router_id),
                package_id: sub.map(|s| s.package_id),
                package_name: sub.and_then(|s| pkg_map.get(&s.package_id).cloned()),
                has_unpaid: unpaid_custs.contains(&c.id),
            }
        })
        .collect();

    Ok(inertia::render(
        "Admin/Whatsapp/Broadcast",
        props! {
            broadcasts,
            routers,
            packages,
            templates,
            customers,
            company_name => settings.company_name,
            gowa_configured,
        },
    ))
}

pub async fn store(
    Authenticated(actor): Authenticated<User>,
    Valid(form): Valid<SendBroadcastForm>,
) -> laravel::Result<Redirect> {
    let bc = gowa::run_broadcast_with_options(
        &actor,
        BroadcastOptions {
            title: form.title.as_deref(),
            target_segment: &form.target_segment,
            message_body: &form.message_body,
            customer_ids: &form.customer_ids,
            router_id: form.router_id,
            package_id: form.package_id,
        },
    )
    .await?;

    inertia::flash(
        "toast",
        format!(
            "Broadcast finished: {}/{} sent ({} failed).",
            bc.sent_count, bc.total_recipients, bc.failed_count
        ),
    )?;
    Ok(redirect!(index))
}

pub async fn logs(
    whatsapp_broadcast: WhatsappBroadcast,
) -> laravel::Result<Json<Vec<DeliveryLogRow>>> {
    let customers: HashMap<i64, String> = Customer::all()
        .await?
        .into_iter()
        .map(|c| (c.id, c.full_name))
        .collect();

    let rows: Vec<DeliveryLogRow> = WhatsappNotificationLog::query()
        .filter(WhatsappNotificationLog::broadcast_id.eq(whatsapp_broadcast.id))
        .order_by(WhatsappNotificationLog::id.desc())
        .get()
        .await?
        .into_iter()
        .map(|l| DeliveryLogRow {
            id: l.id,
            customer_name: customers
                .get(&l.customer_id)
                .cloned()
                .unwrap_or_else(|| "-".to_string()),
            recipient_phone: l.recipient_phone,
            delivery_status: l.delivery_status,
            gateway_response: l.gateway_response,
            created_at: l.created_at.map(|t| t.to_string()),
        })
        .collect();

    Ok(Json(rows))
}
