use laravel::console::{Console, command};
use laravel::model::update;
use laravel::queue;

use crate::actions::billing;
use crate::jobs::{MikrotikProvisioningJob, SendWhatsAppNotificationJob};
use crate::models::{CompanySetting, Invoice, InvoiceStatus, Subscription, SubscriptionStatus};
use crate::services::{mikrotik, system_backup};

pub async fn generate_due_invoices() -> laravel::Result<usize> {
    let settings = CompanySetting::current().await?;
    let today = billing::today_jakarta();
    let lookahead = billing::add_days(today, i64::from(settings.default_due_days.max(1)));

    let subs = Subscription::query()
        .filter(
            Subscription::status.eq(SubscriptionStatus::Active)
                & Subscription::next_billing_date.le(lookahead),
        )
        .get()
        .await?;

    let mut created = 0usize;
    for sub in subs {
        let already_exists = Invoice::query()
            .filter(
                Invoice::subscription_id.eq(sub.id)
                    & (Invoice::status.eq(InvoiceStatus::Unpaid)
                        | Invoice::status.eq(InvoiceStatus::Overdue)),
            )
            .exists()
            .await?;
        if already_exists {
            continue;
        }
        if let Some(inv) = billing::issue_invoice_for_subscription(&sub).await? {
            let _ = queue::dispatch(SendWhatsAppNotificationJob {
                customer_id: sub.customer_id,
                template_key: "invoice_created".to_string(),
                invoice_id: Some(inv.id),
            })
            .await;
            created += 1;
        }
    }

    Ok(created)
}

pub fn resolve_isolation_date(
    sub: &Subscription,
    inv: &Invoice,
    grace_period_days: i16,
) -> laravel::time::civil::Date {
    match sub.isolir_day {
        Some(iso_day) => {
            if inv.due_date < inv.billing_period_start {
                inv.due_date
            } else {
                billing::resolve_isolir_day_date(inv.billing_period_start, iso_day)
            }
        }
        None => billing::add_days(inv.due_date, i64::from(grace_period_days.max(0))),
    }
}

pub async fn isolate_overdue_subscriptions() -> laravel::Result<usize> {
    let (today, is_end_of_day) = billing::now_jakarta_date_and_eod();
    isolate_overdue_subscriptions_at(today, is_end_of_day).await
}

pub async fn isolate_overdue_subscriptions_at(
    today: laravel::time::civil::Date,
    is_end_of_day: bool,
) -> laravel::Result<usize> {
    let settings = CompanySetting::current().await?;

    // First transition Unpaid invoices whose due date has passed (or reached 23:59 WIB today) to Overdue
    let past_due = if is_end_of_day {
        Invoice::query()
            .filter(Invoice::status.eq(InvoiceStatus::Unpaid) & Invoice::due_date.le(today))
            .get()
            .await?
    } else {
        Invoice::query()
            .filter(Invoice::status.eq(InvoiceStatus::Unpaid) & Invoice::due_date.lt(today))
            .get()
            .await?
    };
    for mut inv in past_due {
        update!(inv {
            status: InvoiceStatus::Overdue,
        })
        .await?;
    }

    let active_subs = Subscription::query()
        .filter(
            Subscription::status.eq(SubscriptionStatus::Active)
                & Subscription::auto_isolate.eq(true),
        )
        .get()
        .await?;

    let mut isolated = 0usize;
    for mut sub in active_subs {
        let open_invoice = Invoice::query()
            .filter(
                Invoice::subscription_id.eq(sub.id)
                    & (Invoice::status.eq(InvoiceStatus::Unpaid)
                        | Invoice::status.eq(InvoiceStatus::Overdue)),
            )
            .order_by(Invoice::due_date.asc())
            .first()
            .await?;

        let Some(mut inv) = open_invoice else {
            continue;
        };

        let isolir_date = resolve_isolation_date(&sub, &inv, settings.grace_period_days);
        let deadline_reached = isolir_date < today || (is_end_of_day && isolir_date == today);
        if !deadline_reached {
            continue;
        }

        if inv.status == InvoiceStatus::Unpaid {
            update!(inv {
                status: InvoiceStatus::Overdue,
            })
            .await?;
        }

        let now = laravel::now().timestamp();
        update!(sub {
            status: SubscriptionStatus::Isolated,
            isolated_at: Some(now),
            mikrotik_sync_status: "pending",
            mikrotik_pending_action: Some("isolate".to_string()),
            mikrotik_pending_invoice_id: Some(inv.id),
            mikrotik_pending_notify: true,
        })
        .await?;

        queue::dispatch(MikrotikProvisioningJob {
            subscription_id: sub.id,
            action: "isolate".to_string(),
            triggered_by: "scheduler_auto_isolate".to_string(),
        })
        .await?;

        queue::dispatch(SendWhatsAppNotificationJob {
            customer_id: sub.customer_id,
            template_key: "service_isolated".to_string(),
            invoice_id: Some(inv.id),
        })
        .await?;

        isolated += 1;
    }

    Ok(isolated)
}

pub fn scheduled_reminder_template_for_due_date(
    due_date: laravel::time::civil::Date,
    today: laravel::time::civil::Date,
) -> Option<&'static str> {
    if due_date == billing::add_days(today, 7) {
        Some("reminder_h7")
    } else if due_date == billing::add_days(today, 3) {
        Some("reminder_h3")
    } else if due_date == billing::add_days(today, 1) {
        Some("reminder_h1")
    } else if due_date == today {
        Some("invoice_due_today")
    } else if due_date == billing::add_days(today, -1) {
        Some("invoice_overdue")
    } else {
        None
    }
}

pub fn manual_resend_template_for_due_date(
    due_date: laravel::time::civil::Date,
    today: laravel::time::civil::Date,
) -> &'static str {
    if due_date < today {
        "invoice_overdue"
    } else if due_date == today {
        "invoice_due_today"
    } else if due_date == billing::add_days(today, 1) {
        "reminder_h1"
    } else if due_date <= billing::add_days(today, 3) {
        "reminder_h3"
    } else {
        "reminder_h7"
    }
}

pub async fn send_due_reminders() -> laravel::Result<usize> {
    let today = billing::today_jakarta();

    let unpaid = Invoice::query()
        .filter(
            Invoice::status.eq(InvoiceStatus::Unpaid) | Invoice::status.eq(InvoiceStatus::Overdue),
        )
        .get()
        .await?;

    let mut dispatched = 0usize;
    for inv in unpaid {
        if let Some(key) = scheduled_reminder_template_for_due_date(inv.due_date, today) {
            queue::dispatch(SendWhatsAppNotificationJob {
                customer_id: inv.customer_id,
                template_key: key.to_string(),
                invoice_id: Some(inv.id),
            })
            .await?;
            dispatched += 1;
        }
    }

    Ok(dispatched)
}

pub async fn resend_all_unpaid_reminders() -> laravel::Result<usize> {
    let today = billing::today_jakarta();

    let unpaid = Invoice::query()
        .filter(
            Invoice::status.eq(InvoiceStatus::Unpaid) | Invoice::status.eq(InvoiceStatus::Overdue),
        )
        .order_by(Invoice::due_date.asc())
        .get()
        .await?;

    let mut dispatched = 0usize;
    for inv in unpaid {
        let key = manual_resend_template_for_due_date(inv.due_date, today);
        queue::dispatch(SendWhatsAppNotificationJob {
            customer_id: inv.customer_id,
            template_key: key.to_string(),
            invoice_id: Some(inv.id),
        })
        .await?;
        dispatched += 1;
    }

    Ok(dispatched)
}

/// Generate upcoming monthly invoices for active subscriptions.
#[command("billing:generate-invoices")]
pub async fn cmd_generate_invoices(console: &mut Console) -> laravel::Result<()> {
    let count = generate_due_invoices().await?;
    console.success(format!("Generated {count} new invoice(s)."));
    Ok(())
}

/// Isolate active subscriptions with overdue unpaid invoices.
#[command("billing:isolate-overdue")]
pub async fn cmd_isolate_overdue(console: &mut Console) -> laravel::Result<()> {
    let count = isolate_overdue_subscriptions().await?;
    console.success(format!("Isolated {count} overdue subscription(s)."));
    Ok(())
}

/// Dispatch WhatsApp payment reminders for H-3, due-today, and overdue invoices.
#[command("billing:send-reminders")]
pub async fn cmd_send_reminders(console: &mut Console) -> laravel::Result<()> {
    let count = send_due_reminders().await?;
    console.success(format!("Dispatched {count} WhatsApp reminder job(s)."));
    Ok(())
}

/// Sync PPPoE active session usage from all active MikroTik routers.
#[command("billing:sync-pppoe-usage")]
pub async fn cmd_sync_pppoe_usage(console: &mut Console) -> laravel::Result<()> {
    let (synced, errors) = mikrotik::sync_pppoe_usage().await?;
    console.info(format!(
        "PPPoE usage sync finished: {synced} session(s) recorded, {errors} router error(s)."
    ));
    Ok(())
}

/// Reconcile subscriptions with pending or failed MikroTik provisioning states.
#[command("mikrotik:reconcile-pending")]
pub async fn cmd_reconcile_pending(console: &mut Console) -> laravel::Result<()> {
    let (synced, failed) = mikrotik::reconcile_pending(None).await?;
    console.info(format!(
        "MikroTik reconciliation finished: {synced} synced, {failed} still pending/failed."
    ));
    Ok(())
}

/// Run scheduled encrypted system backup if current Jakarta time matches configuration.
#[command("system:auto-backup")]
pub async fn cmd_auto_backup(
    /// Force running backup immediately regardless of schedule time.
    #[arg(long)]
    force: bool,
    console: &mut Console,
) -> laravel::Result<()> {
    let (ran, message) = system_backup::run_scheduled_backup_if_due(force).await?;
    if ran {
        console.success(message);
    } else {
        console.info(message);
    }
    Ok(())
}

/// Synchronize Go-WhatsApp (GOWA) connection settings from environment variables into company settings.
#[command("gowa:sync-config")]
pub async fn cmd_sync_gowa_config(
    /// Overwrite existing Go-WhatsApp settings in the database.
    #[arg(long)]
    force: bool,
    console: &mut Console,
) -> laravel::Result<()> {
    let url = std::env::var("GOWA_API_URL")
        .unwrap_or_default()
        .trim()
        .trim_end_matches('/')
        .to_string();
    if url.is_empty() {
        console.info("GOWA_API_URL is not configured; skipping Go-WhatsApp synchronization.");
        return Ok(());
    }

    let mut settings = CompanySetting::current().await?;
    let force_env = std::env::var("GOWA_FORCE_SYNC")
        .map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes"))
        .unwrap_or(false);
    let should_force = force || force_env;

    if settings
        .wa_gateway_url
        .as_deref()
        .is_some_and(|u| !u.trim().is_empty())
        && !should_force
    {
        console.info(format!(
            "Go-WhatsApp gateway URL is already configured ({}); preserving existing settings.",
            settings.wa_gateway_url.as_deref().unwrap_or("")
        ));
        return Ok(());
    }

    let user = std::env::var("GOWA_BASIC_AUTH_USER")
        .unwrap_or_default()
        .trim()
        .to_string();
    let password = std::env::var("GOWA_BASIC_AUTH_PASSWORD")
        .unwrap_or_default()
        .trim()
        .to_string();
    let device_id = std::env::var("GOWA_DEVICE_ID")
        .unwrap_or_default()
        .trim()
        .to_string();

    update!(settings {
        wa_gateway_url: Some(url.clone()),
    })
    .await?;

    if !user.is_empty() || should_force {
        let user_opt = (!user.is_empty()).then_some(user);
        update!(settings {
            wa_basic_auth_user: user_opt,
        })
        .await?;
    }

    if !password.is_empty() || should_force {
        if password.is_empty() {
            update!(settings {
                wa_basic_auth_password_encrypted: None::<String>,
            })
            .await?;
        } else {
            update!(settings {
                wa_basic_auth_password_encrypted: Some(password),
            })
            .await?;
        }
    }

    if !device_id.is_empty() || should_force {
        let dev_opt = (!device_id.is_empty()).then_some(device_id);
        update!(settings {
            wa_device_id: dev_opt,
        })
        .await?;
    }

    console.success(format!("Synchronized Go-WhatsApp gateway URL ({url})."));
    Ok(())
}

/// Verify database connectivity and migrations are ready, printing the users row count.
#[command("system:db-ready")]
pub async fn cmd_system_db_ready(console: &mut Console) -> laravel::Result<()> {
    let count = laravel::db::table("users").count().await?;
    console.line(count.to_string());
    Ok(())
}
