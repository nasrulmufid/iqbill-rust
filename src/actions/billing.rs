use laravel::db;
use laravel::model::{create, update};
use laravel::numeric::Decimal;
use laravel::str as lstr;
use laravel::time::{Timestamp, civil::Date};
use laravel::validation::invalid;
use serde::Serialize;
use serde_json::json;

use crate::models::{
    AuditLog, CompanySetting, Customer, Invoice, InvoiceStatus, MikrotikRouter, Package, Payment,
    PaymentStatus, Subscription, SubscriptionStatus, User, UserRole,
};

pub const AUDIT_ACTIVE_PERIOD: &str = "subscription.manual_active_period_updated";
pub const AUDIT_BULK_ACTIVE_PERIOD: &str = "subscription.bulk_active_period_updated";
pub const AUDIT_MANUAL_CASH: &str = "invoice.manual_cash";
pub const AUDIT_VOID_MANUAL_CASH: &str = "invoice.void_manual_cash";

pub fn today_jakarta() -> Date {
    laravel::now()
        .in_tz("Asia/Jakarta")
        .map(|dt| dt.date())
        .unwrap_or_else(|_| laravel::now().date())
}

pub fn now_jakarta_date_and_eod() -> (Date, bool) {
    match laravel::now().in_tz("Asia/Jakarta") {
        Ok(dt) => {
            let is_end_of_day = dt.hour() == 23 && dt.minute() >= 55;
            (dt.date(), is_end_of_day)
        }
        Err(_) => (laravel::now().date(), false),
    }
}

pub fn add_days(date: Date, days: i64) -> Date {
    use laravel::time::ToSpan;
    if days >= 0 {
        date.checked_add(days.days()).unwrap_or(date)
    } else {
        date.checked_sub((-days).days()).unwrap_or(date)
    }
}

pub fn add_month_no_overflow(date: Date) -> Date {
    use laravel::time::ToSpan;
    date.checked_add(1.month()).unwrap_or_else(|_| add_days(date, 30))
}

pub fn normalize_whatsapp_phone(raw: &str) -> String {
    let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return String::new();
    }
    if let Some(rest) = digits.strip_prefix('0') {
        format!("62{rest}")
    } else if digits.starts_with("62") {
        digits
    } else if digits.starts_with('8') {
        format!("62{digits}")
    } else {
        digits
    }
}

pub async fn generate_unique_customer_code() -> laravel::Result<String> {
    let today = today_jakarta();
    let date_part = format!(
        "{:02}{:02}{:02}",
        today.year() % 100,
        today.month(),
        today.day()
    );

    for _ in 0..30 {
        let token = lstr::random(6);
        let digits: u32 = token
            .bytes()
            .fold(0u32, |acc, b| acc.wrapping_mul(31).wrapping_add(u32::from(b)))
            % 999
            + 1;
        let candidate = format!("IQ-{date_part}{digits:03}");
        if !Customer::query()
            .filter(Customer::customer_code.eq(&candidate))
            .exists()
            .await?
        {
            return Ok(candidate);
        }
    }

    let suffix = &lstr::random(4).to_uppercase();
    Ok(format!("IQ-{date_part}{suffix}"))
}

pub fn default_portal_username(customer_code: &str) -> String {
    let trimmed = customer_code.trim();
    let stripped = trimmed
        .strip_prefix("IQ-")
        .or_else(|| trimmed.strip_prefix("iq-"))
        .or_else(|| trimmed.strip_prefix("IQ"))
        .or_else(|| trimmed.strip_prefix("iq"))
        .unwrap_or(trimmed);

    if stripped.is_empty() {
        trimmed.to_string()
    } else {
        stripped.to_string()
    }
}

pub async fn assert_router_allowed(package_id: i64, router_id: i64) -> laravel::Result<()> {
    let assigned_ids: Vec<i64> = db::table("mikrotik_router_package")
        .select(["mikrotik_router_id"])
        .filter(db::col("package_id").eq(package_id))
        .get::<(i64,)>()
        .await?
        .into_iter()
        .map(|(id,)| id)
        .collect();

    if !assigned_ids.is_empty() && !assigned_ids.contains(&router_id) {
        invalid!(mikrotik_router_id => "Selected MikroTik router is not enabled for this package.");
    }

    Ok(())
}

#[derive(Debug, Clone, Serialize)]
pub struct StaticIpConflict {
    pub subscription_id: i64,
    pub customer_id: i64,
    pub customer_name: String,
    pub customer_code: String,
    pub service_username: String,
    pub router_name: String,
    pub status: SubscriptionStatus,
}

pub async fn find_static_ip_conflict(
    ip: &str,
    exclude_subscription_id: Option<i64>,
) -> laravel::Result<Option<StaticIpConflict>> {
    let trimmed = ip.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }

    let mut query = Subscription::query()
        .filter(Subscription::static_ip_address.eq(trimmed))
        .filter(Subscription::status.ne(SubscriptionStatus::Terminated));

    if let Some(exclude_id) = exclude_subscription_id {
        query = query.filter(Subscription::id.ne(exclude_id));
    }

    let Some(existing) = query.order_by(Subscription::id.asc()).first().await? else {
        return Ok(None);
    };

    let customer = Customer::find(existing.customer_id).await?;
    let router = MikrotikRouter::find(existing.mikrotik_router_id).await?;

    Ok(Some(StaticIpConflict {
        subscription_id: existing.id,
        customer_id: existing.customer_id,
        customer_name: customer
            .as_ref()
            .map(|c| c.full_name.clone())
            .unwrap_or_else(|| format!("Customer #{}", existing.customer_id)),
        customer_code: customer
            .map(|c| c.customer_code)
            .unwrap_or_else(|| "-".to_string()),
        service_username: existing.service_username,
        router_name: router
            .map(|r| r.name)
            .unwrap_or_else(|| format!("Router #{}", existing.mikrotik_router_id)),
        status: existing.status,
    }))
}

pub async fn assert_static_ip_available(
    raw_ip: Option<&str>,
    exclude_subscription_id: Option<i64>,
) -> laravel::Result<Option<String>> {
    let Some(trimmed) = raw_ip.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };

    let Ok(parsed) = trimmed.parse::<std::net::IpAddr>() else {
        invalid!(static_ip_address => "PPPoE IP harus berupa alamat IPv4/IPv6 yang valid.");
    };
    let normalized = parsed.to_string();

    if let Some(conflict) = find_static_ip_conflict(&normalized, exclude_subscription_id).await? {
        invalid!(
            static_ip_address => format!(
                "IP {normalized} sudah dipakai oleh {} ({}, PPPoE: {}, Router: {}).",
                conflict.customer_name,
                conflict.customer_code,
                conflict.service_username,
                conflict.router_name,
            )
        );
    }

    Ok(Some(normalized))
}

/// Sumopod QRIS gateway fee (0.7% + Rp 300) rounded up to the nearest integer.
pub fn calculate_gateway_fee(base: Decimal) -> Decimal {
    let base_f = base.to_string().parse::<f64>().unwrap_or(0.0);
    let fee = (base_f * 0.007 + 300.0).ceil() as i64;
    Decimal::from(fee)
}

pub fn resolve_isolir_day_date(period_start: Date, isolir_day: i16) -> Date {
    let target_day = isolir_day.clamp(1, 31) as i8;
    let clamped = target_day.min(period_start.days_in_month());
    let candidate = Date::new(period_start.year(), period_start.month(), clamped)
        .unwrap_or(period_start);

    if candidate < period_start {
        let next_month = add_month_no_overflow(period_start);
        let next_day = target_day.min(next_month.days_in_month());
        Date::new(next_month.year(), next_month.month(), next_day).unwrap_or(next_month)
    } else {
        candidate
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaymentCycleResolution {
    pub next_billing_date: Date,
    pub billing_day: i16,
    pub isolir_day: Option<i16>,
    pub cycle_reset_from_payment: bool,
}

/// Resolve active-until date & billing cycle when an invoice is paid.
///
/// Prepaid rule: if the subscription was already `Isolated` or `PendingInstallation`,
/// grant a full 1-month active period starting from the payment date (`today + 1 month`)
/// and shift `billing_day` / `isolir_day` to match the new active cycle.
/// If the subscription is still `Active`, extend seamlessly from `billing_period_end + 1`.
pub fn resolve_payment_cycle(
    sub: &Subscription,
    invoice: &Invoice,
    today: Date,
) -> PaymentCycleResolution {
    let standard_next = add_days(invoice.billing_period_end, 1);
    let was_inactive = matches!(
        sub.status,
        SubscriptionStatus::Isolated | SubscriptionStatus::PendingInstallation
    );
    let from_payment = add_month_no_overflow(today);
    let cycle_reset =
        was_inactive && from_payment > standard_next && from_payment > sub.next_billing_date;

    let candidate = if was_inactive && from_payment > standard_next {
        from_payment
    } else {
        standard_next
    };

    let next_billing_date = if sub.next_billing_date > candidate {
        sub.next_billing_date
    } else {
        candidate
    };

    let (billing_day, isolir_day) = if cycle_reset {
        let new_day = i16::from(next_billing_date.day()).clamp(1, 31);
        (new_day, sub.isolir_day.map(|_| new_day))
    } else {
        (sub.billing_day, sub.isolir_day)
    };

    PaymentCycleResolution {
        next_billing_date,
        billing_day,
        isolir_day,
        cycle_reset_from_payment: cycle_reset,
    }
}

pub async fn issue_invoice_for_subscription(
    subscription: &Subscription,
) -> laravel::Result<Option<Invoice>> {
    issue_invoice_with_options(subscription, None, None).await
}

pub async fn issue_invoice_with_options(
    subscription: &Subscription,
    due_date_override: Option<Date>,
    initial_status: Option<InvoiceStatus>,
) -> laravel::Result<Option<Invoice>> {
    let settings = CompanySetting::current().await?;
    let package = Package::find_or_fail(subscription.package_id).await?;

    let period_start = subscription.next_billing_date;
    let period_end = add_days(add_month_no_overflow(period_start), -1);

    let exists = Invoice::query()
        .filter(
            Invoice::subscription_id.eq(subscription.id)
                & Invoice::billing_period_start.eq(period_start),
        )
        .exists()
        .await?;

    if exists {
        return Ok(None);
    }

    let subtotal_f = package.price.to_string().parse::<f64>().unwrap_or(0.0);
    let tax_rate_f = package.tax_rate.to_string().parse::<f64>().unwrap_or(0.0);
    let tax_amount_cents = (subtotal_f * (tax_rate_f / 100.0) * 100.0).round() as i64;
    let tax_amount = Decimal::from(tax_amount_cents) / Decimal::from(100);
    let base = package.price.clone() + tax_amount.clone();

    let gateway_fee_charged = if settings.sumopod_fee_bearer == "customer" {
        calculate_gateway_fee(base.clone())
    } else {
        Decimal::from(0)
    };
    let total_amount = base + gateway_fee_charged.clone();

    let due_date = due_date_override.unwrap_or(period_start);
    let status = initial_status.unwrap_or(InvoiceStatus::Unpaid);

    let tmp_number = format!("TMP-{}", lstr::uuid());
    let public_token = lstr::random(32);

    let mut invoice = create!(Invoice {
        invoice_number: tmp_number,
        public_token,
        subscription_id: subscription.id,
        customer_id: subscription.customer_id,
        billing_period_start: period_start,
        billing_period_end: period_end,
        subtotal: package.price,
        tax_amount,
        gateway_fee_charged,
        total_amount,
        payment_attempt_count: 0,
        status,
        due_date,
        paid_at: None::<Timestamp>,
        cancelled_reason: None::<String>,
    })
    .await?;

    let prefix = if settings.invoice_prefix.trim().is_empty() {
        "INV"
    } else {
        settings.invoice_prefix.trim()
    };
    let final_number = format!(
        "{prefix}-{:04}{:02}-{:06}",
        period_start.year(),
        period_start.month(),
        invoice.id
    );

    update!(invoice {
        invoice_number: final_number,
    })
    .await?;

    Ok(Some(invoice))
}

pub async fn receive_cash(
    subscription: &Subscription,
    explicit_invoice: Option<&Invoice>,
    actor: Option<&User>,
    ip_address: Option<&str>,
) -> laravel::Result<(Invoice, Payment)> {
    receive_cash_internal(subscription, explicit_invoice, actor, ip_address, true).await
}

async fn receive_cash_internal(
    subscription: &Subscription,
    explicit_invoice: Option<&Invoice>,
    actor: Option<&User>,
    ip_address: Option<&str>,
    send_notifications: bool,
) -> laravel::Result<(Invoice, Payment)> {
    let mut sub = Subscription::find_or_fail(subscription.id).await?;

    if matches!(
        sub.status,
        SubscriptionStatus::Suspended | SubscriptionStatus::Terminated
    ) {
        return Err(laravel::abort_with(
            422,
            format!(
                "Cannot record cash payment for subscription in status '{:?}'.",
                sub.status
            ),
        ));
    }

    let mut target_invoice = match explicit_invoice {
        Some(inv) => Some(Invoice::find_or_fail(inv.id).await?),
        None => Invoice::query()
            .filter(
                Invoice::subscription_id.eq(sub.id)
                    & (Invoice::status.eq(InvoiceStatus::Unpaid)
                        | Invoice::status.eq(InvoiceStatus::Overdue)),
            )
            .order_by(Invoice::id.desc())
            .first()
            .await?,
    };

    if target_invoice.is_none() {
        target_invoice = issue_invoice_for_subscription(&sub).await?;

        if target_invoice.is_none() {
            let latest = Invoice::query()
                .filter(
                    Invoice::subscription_id.eq(sub.id)
                        & Invoice::status.ne(InvoiceStatus::Cancelled),
                )
                .order_by(Invoice::id.desc())
                .first()
                .await?;

            if let Some(latest_inv) = latest {
                if latest_inv.status == InvoiceStatus::Paid {
                    let next_start = add_days(latest_inv.billing_period_end, 1);
                    if sub.next_billing_date <= latest_inv.billing_period_start {
                        update!(sub {
                            next_billing_date: next_start,
                        })
                        .await?;
                    }
                    target_invoice = issue_invoice_for_subscription(&sub).await?;
                } else {
                    target_invoice = Some(latest_inv);
                }
            }
        }
    }

    let mut invoice = target_invoice.ok_or_else(|| {
        laravel::abort_with(422, "Unable to resolve or issue an invoice for cash payment.")
    })?;

    if invoice.subscription_id != sub.id {
        return Err(laravel::abort_with(
            422,
            "Invoice does not belong to the specified subscription.",
        ));
    }

    if invoice.status == InvoiceStatus::Cancelled {
        return Err(laravel::abort_with(
            422,
            "Cannot record cash payment for a cancelled invoice.",
        ));
    }

    if invoice.status == InvoiceStatus::Paid {
        let existing_payment = Payment::query()
            .filter(
                Payment::invoice_id.eq(invoice.id) & Payment::status.eq(PaymentStatus::Paid),
            )
            .order_by(Payment::id.desc())
            .first()
            .await?
            .ok_or_else(|| laravel::abort_with(404, "Paid payment record not found."))?;
        return Ok((invoice, existing_payment));
    }

    db::table("payments")
        .filter(db::col("invoice_id").eq(invoice.id) & db::col("status").eq("pending"))
        .update(db::values! { status: "cancelled" })
        .await?;

    let attempt = invoice.payment_attempt_count + 1;
    let payment_code = format!("CASH-{}-{attempt:02}", invoice.invoice_number);
    let now = laravel::now().timestamp();

    let payment = create!(Payment {
        invoice_id: invoice.id,
        attempt_number: attempt,
        payment_code: payment_code.clone(),
        external_reference: None::<String>,
        gateway: "manual_cash",
        amount: invoice.total_amount.clone(),
        gateway_fee: Decimal::from(0),
        net_amount: invoice.total_amount.clone(),
        qris_string: None::<String>,
        payment_url: None::<String>,
        qris_expires_at: None::<Timestamp>,
        status: PaymentStatus::Paid,
        paid_at: Some(now),
        settled_at: Some(now),
        recorded_by_user_id: actor.map(|u| u.id),
    })
    .await?;

    let old_status = invoice.status;
    update!(invoice {
        payment_attempt_count: attempt,
        status: InvoiceStatus::Paid,
        paid_at: Some(now),
    })
    .await?;

    let old_sub_status = sub.status;
    let old_sub_next_billing_date = sub.next_billing_date;
    let old_sub_billing_day = sub.billing_day;
    let old_sub_isolir_day = sub.isolir_day;
    let needs_restore = matches!(
        sub.status,
        SubscriptionStatus::Isolated | SubscriptionStatus::PendingInstallation
    );
    let today = today_jakarta();
    let cycle = resolve_payment_cycle(&sub, &invoice, today);

    if needs_restore {
        let activated = sub.activated_at.unwrap_or(now);
        update!(sub {
            next_billing_date: cycle.next_billing_date,
            billing_day: cycle.billing_day,
            isolir_day: cycle.isolir_day,
            status: SubscriptionStatus::Active,
            activated_at: Some(activated),
            isolated_at: None::<Timestamp>,
            mikrotik_sync_status: "pending",
            mikrotik_pending_action: Some("restore".to_string()),
            mikrotik_pending_invoice_id: Some(invoice.id),
            mikrotik_pending_notify: true,
        })
        .await?;
    } else {
        update!(sub {
            next_billing_date: cycle.next_billing_date,
        })
        .await?;
    }

    create!(AuditLog {
        user_id: actor.map(|u| u.id),
        action: AUDIT_MANUAL_CASH,
        auditable_type: "Invoice",
        auditable_id: invoice.id,
        old_values: Some(json!({
            "status": old_status,
            "subscription_status": old_sub_status,
            "subscription_next_billing_date": old_sub_next_billing_date.to_string(),
            "subscription_billing_day": old_sub_billing_day,
            "subscription_isolir_day": old_sub_isolir_day,
        })),
        new_values: Some(json!({
            "status": InvoiceStatus::Paid,
            "payment_code": payment_code,
            "subscription_status": sub.status,
            "subscription_next_billing_date": sub.next_billing_date.to_string(),
            "subscription_billing_day": sub.billing_day,
            "subscription_isolir_day": sub.isolir_day,
            "cycle_reset_from_payment": cycle.cycle_reset_from_payment,
        })),
        ip_address: ip_address.map(str::to_string),
        created_at: Some(now),
    })
    .await?;

    if send_notifications {
        crate::services::telegram::notify_payment_received(&payment).await;

        if let Ok(settings) = CompanySetting::current().await
            && settings
                .wa_gateway_url
                .as_deref()
                .is_some_and(|u| !u.trim().is_empty())
            && let Ok(Some(customer)) = Customer::find(invoice.customer_id).await
        {
            let _ = crate::services::gowa::send_template_notification(
                &customer,
                "payment_receipt",
                Some(&invoice),
            )
            .await;
        }
    }

    Ok((invoice, payment))
}

pub struct VoidCashResult {
    pub invoice: Invoice,
    pub payment: Payment,
    pub subscription: Subscription,
    pub old_next_billing_date: Date,
    pub new_next_billing_date: Date,
    pub re_isolated: bool,
}

pub async fn void_cash_payment(
    invoice: &Invoice,
    reason: &str,
    actor: Option<&User>,
    ip_address: Option<&str>,
) -> laravel::Result<VoidCashResult> {
    let clean_reason = reason.trim();
    if clean_reason.is_empty() {
        invalid!(reason => "Reason is required to void a cash payment.");
    }

    let mut invoice = Invoice::find_or_fail(invoice.id).await?;
    if invoice.status != InvoiceStatus::Paid {
        return Err(laravel::abort_with(
            422,
            "Only paid invoices can have their cash payment voided.",
        ));
    }

    let mut paid_payment = Payment::query()
        .filter(Payment::invoice_id.eq(invoice.id) & Payment::status.eq(PaymentStatus::Paid))
        .order_by(Payment::id.desc())
        .first()
        .await?
        .ok_or_else(|| laravel::abort_with(422, "No paid payment record found for this invoice."))?;

    if paid_payment.gateway != "manual_cash" {
        return Err(laravel::abort_with(
            422,
            "Only manual cash payments can be voided. Online gateway payments cannot be voided here.",
        ));
    }

    let now = laravel::now().timestamp();
    let today = today_jakarta();
    let restored_invoice_status = if today > invoice.due_date {
        InvoiceStatus::Overdue
    } else {
        InvoiceStatus::Unpaid
    };

    update!(paid_payment {
        status: PaymentStatus::Cancelled,
        paid_at: None::<Timestamp>,
        settled_at: None::<Timestamp>,
    })
    .await?;

    update!(invoice {
        status: restored_invoice_status,
        paid_at: None::<Timestamp>,
    })
    .await?;

    let mut sub = Subscription::find_or_fail(invoice.subscription_id).await?;
    let old_sub_status = sub.status;
    let old_next_billing_date = sub.next_billing_date;

    let has_newer_paid_invoice = Invoice::query()
        .filter(
            Invoice::subscription_id.eq(sub.id)
                & Invoice::status.eq(InvoiceStatus::Paid)
                & Invoice::billing_period_start.gt(invoice.billing_period_start),
        )
        .exists()
        .await?;

    let cash_audit = AuditLog::query()
        .filter(AuditLog::action.eq(AUDIT_MANUAL_CASH) & AuditLog::auditable_id.eq(invoice.id))
        .order_by(AuditLog::id.desc())
        .first()
        .await?;

    let prior_next_billing = cash_audit
        .as_ref()
        .and_then(|log| log.old_values.as_ref())
        .and_then(|v| v["subscription_next_billing_date"].as_str())
        .and_then(|s| s.parse::<Date>().ok());
    let prior_sub_status = cash_audit
        .as_ref()
        .and_then(|log| log.old_values.as_ref())
        .and_then(|v| v["subscription_status"].as_str())
        .map(str::to_string);
    let prior_billing_day = cash_audit
        .as_ref()
        .and_then(|log| log.old_values.as_ref())
        .and_then(|v| v["subscription_billing_day"].as_i64())
        .map(|d| d as i16);
    let prior_isolir_day = cash_audit
        .as_ref()
        .and_then(|log| log.old_values.as_ref())
        .and_then(|v| v.get("subscription_isolir_day"))
        .map(|v| v.as_i64().map(|d| d as i16));

    let expected_extended_date = add_days(invoice.billing_period_end, 1);
    let reverted_next_billing = if has_newer_paid_invoice {
        sub.next_billing_date
    } else if let Some(prior_date) = prior_next_billing {
        prior_date
    } else if sub.next_billing_date == expected_extended_date {
        invoice.billing_period_start
    } else {
        sub.next_billing_date
    };
    let reverted_billing_day = if has_newer_paid_invoice {
        sub.billing_day
    } else {
        prior_billing_day.unwrap_or(sub.billing_day)
    };
    let reverted_isolir_day = if has_newer_paid_invoice {
        sub.isolir_day
    } else {
        prior_isolir_day.unwrap_or(sub.isolir_day)
    };

    let should_re_isolate = !has_newer_paid_invoice
        && (prior_sub_status.as_deref() == Some("isolated")
            || (prior_sub_status.is_none()
                && sub.status == SubscriptionStatus::Active
                && sub.auto_isolate
                && reverted_next_billing < today
                && invoice.due_date < today));

    if should_re_isolate {
        update!(sub {
            next_billing_date: reverted_next_billing,
            billing_day: reverted_billing_day,
            isolir_day: reverted_isolir_day,
            status: SubscriptionStatus::Isolated,
            isolated_at: Some(now),
            mikrotik_sync_status: "pending",
            mikrotik_pending_action: Some("isolate".to_string()),
            mikrotik_pending_invoice_id: Some(invoice.id),
            mikrotik_pending_notify: false,
        })
        .await?;
    } else if reverted_next_billing != sub.next_billing_date
        || reverted_billing_day != sub.billing_day
        || reverted_isolir_day != sub.isolir_day
    {
        update!(sub {
            next_billing_date: reverted_next_billing,
            billing_day: reverted_billing_day,
            isolir_day: reverted_isolir_day,
        })
        .await?;
    }

    create!(AuditLog {
        user_id: actor.map(|u| u.id),
        action: AUDIT_VOID_MANUAL_CASH,
        auditable_type: "Invoice",
        auditable_id: invoice.id,
        old_values: Some(json!({
            "invoice_status": InvoiceStatus::Paid,
            "payment_code": paid_payment.payment_code,
            "subscription_status": old_sub_status,
            "subscription_next_billing_date": old_next_billing_date.to_string(),
        })),
        new_values: Some(json!({
            "invoice_status": invoice.status,
            "payment_status": PaymentStatus::Cancelled,
            "subscription_status": sub.status,
            "subscription_next_billing_date": sub.next_billing_date.to_string(),
            "re_isolated": should_re_isolate,
            "reason": clean_reason,
        })),
        ip_address: ip_address.map(str::to_string),
        created_at: Some(now),
    })
    .await?;

    Ok(VoidCashResult {
        invoice,
        payment: paid_payment,
        subscription: sub,
        old_next_billing_date,
        new_next_billing_date: reverted_next_billing,
        re_isolated: should_re_isolate,
    })
}

pub struct ActivePeriodResult {
    pub subscription: Subscription,
    pub old_date: Date,
    pub new_date: Date,
    pub delta_days: i64,
    pub changed: bool,
    pub auto_restored: bool,
}

pub async fn update_active_period(
    subscription: &Subscription,
    new_date: Date,
    actor: Option<&User>,
    ip_address: Option<&str>,
    reason: Option<&str>,
) -> laravel::Result<ActivePeriodResult> {
    let mut sub = Subscription::find_or_fail(subscription.id).await?;
    let today = today_jakarta();
    let old_date = sub.next_billing_date;
    let delta_days = i64::from((new_date - old_date).get_days());
    let date_changed = old_date != new_date;
    let should_auto_restore = sub.status == SubscriptionStatus::Isolated && new_date > today;

    if !date_changed && !should_auto_restore {
        return Ok(ActivePeriodResult {
            subscription: sub,
            old_date,
            new_date,
            delta_days: 0,
            changed: false,
            auto_restored: false,
        });
    }

    let old_status = sub.status;
    let old_isolated_at = sub.isolated_at;
    let now = laravel::now().timestamp();

    if should_auto_restore {
        let activated = sub.activated_at.unwrap_or(now);
        update!(sub {
            next_billing_date: new_date,
            status: SubscriptionStatus::Active,
            activated_at: Some(activated),
            isolated_at: None::<Timestamp>,
            mikrotik_sync_status: "pending",
            mikrotik_pending_action: Some("restore".to_string()),
            mikrotik_pending_notify: true,
        })
        .await?;
    } else {
        update!(sub {
            next_billing_date: new_date,
        })
        .await?;
    }

    let clean_reason = reason.map(str::trim).filter(|s| !s.is_empty());

    create!(AuditLog {
        user_id: actor.map(|u| u.id),
        action: AUDIT_ACTIVE_PERIOD,
        auditable_type: "Subscription",
        auditable_id: sub.id,
        old_values: Some(json!({
            "next_billing_date": old_date.to_string(),
            "status": old_status,
            "isolated_at": old_isolated_at.map(|t| t.to_string()),
        })),
        new_values: Some(json!({
            "next_billing_date": new_date.to_string(),
            "status": sub.status,
            "isolated_at": sub.isolated_at.map(|t| t.to_string()),
            "delta_days": delta_days,
            "auto_restored": should_auto_restore,
            "reason": clean_reason,
        })),
        ip_address: ip_address.map(str::to_string),
        created_at: Some(now),
    })
    .await?;

    Ok(ActivePeriodResult {
        subscription: sub,
        old_date,
        new_date,
        delta_days,
        changed: true,
        auto_restored: should_auto_restore,
    })
}

pub struct BulkActivePeriodResult {
    pub batch_id: String,
    pub updated_count: usize,
    pub updated_customer_count: usize,
    pub skipped_customer_count: usize,
}

pub async fn bulk_adjust_active_period(
    target_scope: &str,
    customer_ids: &[i64],
    delta_days: i64,
    actor: Option<&User>,
    ip_address: Option<&str>,
    reason: Option<&str>,
) -> laravel::Result<BulkActivePeriodResult> {
    if delta_days == 0 {
        invalid!(delta_days => "Bulk adjustment delta days cannot be zero.");
    }

    let batch_id = lstr::uuid().to_string();
    let clean_reason = reason.map(str::trim).filter(|s| !s.is_empty());
    let now = laravel::now().timestamp();

    let all_active = Subscription::query()
        .filter(Subscription::status.eq(SubscriptionStatus::Active))
        .order_by(Subscription::id.asc())
        .get()
        .await?;

    let target_subs: Vec<Subscription> = if target_scope == "selected" {
        all_active
            .into_iter()
            .filter(|s| customer_ids.contains(&s.customer_id))
            .collect()
    } else {
        all_active
    };

    let mut updated_customers = std::collections::HashSet::new();
    let mut updated_count = 0usize;

    for mut sub in target_subs {
        let old_date = sub.next_billing_date;
        let new_date = add_days(old_date, delta_days);

        update!(sub {
            next_billing_date: new_date,
        })
        .await?;

        updated_customers.insert(sub.customer_id);
        updated_count += 1;

        create!(AuditLog {
            user_id: actor.map(|u| u.id),
            action: AUDIT_BULK_ACTIVE_PERIOD,
            auditable_type: "Subscription",
            auditable_id: sub.id,
            old_values: Some(json!({ "next_billing_date": old_date.to_string() })),
            new_values: Some(json!({
                "batch_id": batch_id,
                "target_scope": target_scope,
                "next_billing_date": new_date.to_string(),
                "delta_days": delta_days,
                "reason": clean_reason,
            })),
            ip_address: ip_address.map(str::to_string),
            created_at: Some(now),
        })
        .await?;
    }

    let skipped_customer_count = if target_scope == "selected" {
        let mut unique_selected = customer_ids.to_vec();
        unique_selected.sort_unstable();
        unique_selected.dedup();
        unique_selected
            .into_iter()
            .filter(|cid| !updated_customers.contains(cid))
            .count()
    } else {
        0
    };

    Ok(BulkActivePeriodResult {
        batch_id,
        updated_count,
        updated_customer_count: updated_customers.len(),
        skipped_customer_count,
    })
}

pub struct RegisterCustomerInput {
    pub customer_code: Option<String>,
    pub full_name: String,
    pub nik_npwp: Option<String>,
    pub phone_whatsapp: String,
    pub email: Option<String>,
    pub installation_address: String,
    pub latitude: Option<Decimal>,
    pub longitude: Option<Decimal>,
    pub portal_username: Option<String>,
    pub portal_password: Option<String>,
    pub package_id: Option<i64>,
    pub mikrotik_router_id: Option<i64>,
    pub service_username: Option<String>,
    pub service_password: Option<String>,
    pub static_ip_address: Option<String>,
    pub isolir_profile_name: Option<String>,
    pub billing_day: Option<i16>,
    pub isolir_day: Option<i16>,
    pub auto_isolate: bool,
    pub payment_method: String,
}

pub struct OnboardingResult {
    pub customer: Customer,
    pub user: User,
    pub subscription: Option<Subscription>,
    pub portal_username: String,
    pub portal_password: String,
    pub wa_notification_sent: Option<bool>,
}

pub async fn register_customer(
    input: RegisterCustomerInput,
    actor: Option<&User>,
    ip_address: Option<&str>,
) -> laravel::Result<OnboardingResult> {
    if let (Some(pkg_id), Some(router_id)) = (input.package_id, input.mikrotik_router_id) {
        assert_router_allowed(pkg_id, router_id).await?;
    }

    let customer_code = match input
        .customer_code
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(code) => {
            if Customer::query()
                .filter(Customer::customer_code.eq(code))
                .exists()
                .await?
            {
                invalid!(customer_code => "Customer code is already taken.");
            }
            code.to_string()
        }
        None => generate_unique_customer_code().await?,
    };

    let portal_username = match input
        .portal_username
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(u) => u.to_string(),
        None => default_portal_username(&customer_code),
    };

    if User::query()
        .filter(User::username.eq(&portal_username))
        .exists()
        .await?
    {
        invalid!(portal_username => "Portal username is already taken.");
    }

    let portal_password = match input
        .portal_password
        .as_deref()
        .filter(|s| !s.is_empty())
    {
        Some(p) => p.to_string(),
        None => lstr::random(12),
    };

    let normalized_phone = normalize_whatsapp_phone(&input.phone_whatsapp);
    let phone_whatsapp = if normalized_phone.is_empty() {
        input.phone_whatsapp.trim().to_string()
    } else {
        normalized_phone
    };

    let email = input
        .email
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_lowercase);

    let user_email = match &email {
        Some(e) if !User::query().filter(User::email.eq(e)).exists().await? => Some(e.clone()),
        _ => None,
    };

    let user_phone = if !User::query()
        .filter(User::phone.eq(&phone_whatsapp))
        .exists()
        .await?
    {
        Some(phone_whatsapp.clone())
    } else {
        None
    };

    if let Some(pkg_id) = input.package_id
        && let Some(router_id) = input.mikrotik_router_id
    {
        assert_router_allowed(pkg_id, router_id).await?;
        let candidate_pppoe = input
            .service_username
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&portal_username);
        if Subscription::query()
            .filter(Subscription::service_username.eq(candidate_pppoe))
            .exists()
            .await?
        {
            invalid!(service_username => "PPPoE service username is already in use.");
        }
    }

    let validated_static_ip =
        assert_static_ip_available(input.static_ip_address.as_deref(), None).await?;

    let user = create!(User {
        name: input.full_name.trim(),
        email: user_email,
        username: Some(portal_username.clone()),
        phone: user_phone,
        email_verified_at: Some(laravel::now()),
        password: portal_password.as_str(),
        role: UserRole::Customer,
        is_active: true,
        must_change_password: false,
        password_changed_at: None::<Timestamp>,
        last_login_at: None::<Timestamp>,
    })
    .await?;

    let customer = create!(Customer {
        user_id: Some(user.id),
        customer_code,
        full_name: input.full_name.trim(),
        nik_npwp: input
            .nik_npwp
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string),
        phone_whatsapp,
        email,
        installation_address: input.installation_address.trim(),
        latitude: input.latitude,
        longitude: input.longitude,
    })
    .await?;

    let mut subscription = None;
    let mut wa_notification_sent = None;

    if let (Some(pkg_id), Some(router_id)) = (input.package_id, input.mikrotik_router_id) {
        let today = today_jakarta();
        let billing_day = input.billing_day.unwrap_or(i16::from(today.day())).clamp(1, 31);
        let isolir_day = input.isolir_day.map(|d| d.clamp(1, 31)).unwrap_or(billing_day);
        let is_cash = input.payment_method == "cash";

        let pppoe_username = input
            .service_username
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&portal_username)
            .to_string();

        if Subscription::query()
            .filter(Subscription::service_username.eq(&pppoe_username))
            .exists()
            .await?
        {
            invalid!(service_username => "PPPoE service username is already in use.");
        }

        let pppoe_password = input
            .service_password
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or(&portal_password);

        let sub = create!(Subscription {
            customer_id: customer.id,
            package_id: pkg_id,
            mikrotik_router_id: router_id,
            service_username: pppoe_username,
            service_password_encrypted: pppoe_password,
            static_ip_address: validated_static_ip,
            isolir_profile_name: input
                .isolir_profile_name
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string),
            billing_day,
            isolir_day: Some(isolir_day),
            auto_isolate: input.auto_isolate,
            next_billing_date: today,
            status: if is_cash {
                SubscriptionStatus::Active
            } else {
                SubscriptionStatus::PendingInstallation
            },
            activated_at: if is_cash { Some(laravel::now()) } else { None },
            isolated_at: None::<Timestamp>,
            mikrotik_sync_status: "pending",
            mikrotik_pending_action: Some("sync_secret".to_string()),
            mikrotik_pending_notify: false,
            mikrotik_pending_invoice_id: None::<i64>,
            mikrotik_sync_attempts: 0,
            mikrotik_last_sync_error: None::<String>,
            mikrotik_last_synced_at: None::<Timestamp>,
        })
        .await?;

        let _ = laravel::queue::dispatch(crate::jobs::MikrotikProvisioningJob {
            subscription_id: sub.id,
            action: "sync_secret".to_string(),
            triggered_by: "manual_noc".to_string(),
        })
        .await;

        let initial_due_date = add_days(today, 1);
        if is_cash {
            let inv = issue_invoice_with_options(&sub, Some(initial_due_date), None).await?;
            let _ = receive_cash_internal(&sub, inv.as_ref(), actor, ip_address, false).await?;
        } else if let Some(inv) =
            issue_invoice_with_options(&sub, Some(initial_due_date), None).await?
        {
            let settings = CompanySetting::current().await?;

            if settings.pregenerate_qris_on_invoice
                && settings
                    .sumopod_api_key_encrypted
                    .as_deref()
                    .is_some_and(|k| !k.trim().is_empty())
            {
                let _ = crate::services::sumopod::get_or_create_active_session(&inv).await;
            }

            if settings
                .wa_gateway_url
                .as_deref()
                .is_some_and(|u| !u.trim().is_empty())
            {
                let sent = crate::services::gowa::send_template_notification(
                    &customer,
                    "invoice_created",
                    Some(&inv),
                )
                .await
                .unwrap_or(false);
                wa_notification_sent = Some(sent);
            }
        }

        subscription = Some(Subscription::find_or_fail(sub.id).await?);
    }

    Ok(OnboardingResult {
        customer,
        user,
        subscription,
        portal_username,
        portal_password,
        wa_notification_sent,
    })
}
