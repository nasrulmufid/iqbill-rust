use laravel::inertia::{self, props};
use laravel::prelude::*;

use crate::models::{
    CompanySetting, Customer, Invoice, InvoiceStatus, Package, PaymentStatus, Subscription,
};
use crate::services::sumopod;

#[laravel::query]
pub struct PublicPaymentQuery {
    pub cancelled: Option<String>,
    pub new_session: Option<String>,
}

fn is_truthy(flag: Option<&str>) -> bool {
    flag.is_some_and(|v| {
        matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "1" | "true" | "yes"
        )
    })
}

pub async fn show(
    Params(public_token): Params<String>,
    Query(query): Query<PublicPaymentQuery>,
) -> laravel::Result<Response> {
    let Some(mut invoice) = Invoice::query()
        .filter(Invoice::public_token.eq(&public_token))
        .first()
        .await?
    else {
        return Err(laravel::abort(404));
    };

    if invoice.status == InvoiceStatus::Cancelled {
        return Err(laravel::abort(404));
    }

    let customer = Customer::find_or_fail(invoice.customer_id).await?;
    let subscription = Subscription::find_or_fail(invoice.subscription_id).await?;
    let package = Package::find(subscription.package_id).await?;
    let company = CompanySetting::current().await?;

    if invoice.status == InvoiceStatus::Paid {
        return render_paid(&invoice, &customer, package.as_ref(), &company);
    }

    let retry_url = format!("/bayar/{}?new_session=1", invoice.public_token);

    if is_truthy(query.cancelled.as_deref()) {
        let _ = sumopod::sync_invoice_pending_payments(&invoice).await;
        invoice = Invoice::find_or_fail(invoice.id).await?;
        if invoice.status == InvoiceStatus::Paid {
            return render_paid(&invoice, &customer, package.as_ref(), &company);
        }

        return render_fallback(
            &invoice,
            &customer,
            package.as_ref(),
            &company,
            "Previous payment session was cancelled or expired. Click below to generate a fresh QRIS payment link.",
            Some(&retry_url),
            Some("Generate New Payment Link"),
        );
    }

    let force_new = is_truthy(query.new_session.as_deref());
    match sumopod::get_or_create_active_session_with_options(&invoice, force_new).await {
        Ok(payment) if payment.status == PaymentStatus::Paid => {
            invoice = Invoice::find_or_fail(invoice.id).await?;
            render_paid(&invoice, &customer, package.as_ref(), &company)
        }
        Ok(payment)
            if payment
                .payment_url
                .as_deref()
                .is_some_and(|u| u.starts_with("https://") || u.starts_with("http://")) =>
        {
            let url = payment.payment_url.unwrap();
            Ok(Redirect::to(&url)
                .into_response()
                .with_header("cache-control", "no-store, private"))
        }
        Ok(_) => render_fallback(
            &invoice,
            &customer,
            package.as_ref(),
            &company,
            "Invalid payment redirect URL received from gateway.",
            Some(&retry_url),
            None,
        ),
        Err(err) => render_fallback(
            &invoice,
            &customer,
            package.as_ref(),
            &company,
            &err,
            Some(&retry_url),
            None,
        ),
    }
}

fn render_paid(
    invoice: &Invoice,
    customer: &Customer,
    package: Option<&Package>,
    company: &CompanySetting,
) -> laravel::Result<Response> {
    let page = inertia::render(
        "Public/PaymentPaid",
        props! {
            invoice => serde_json::json!({
                "invoice_number": invoice.invoice_number,
                "billing_period_start": invoice.billing_period_start.to_string(),
                "billing_period_end": invoice.billing_period_end.to_string(),
                "total_amount": invoice.total_amount.to_string(),
                "paid_at": invoice.paid_at.map(|t| t.to_string()),
            }),
            masked_name => customer.masked_name(),
            package_name => package.map(|p| p.name.clone()).unwrap_or_else(|| "Internet".to_string()),
            company_name => company.company_name.clone(),
        },
    );
    Ok(page
        .into_response()
        .with_header("cache-control", "no-store, private"))
}

fn render_fallback(
    invoice: &Invoice,
    customer: &Customer,
    package: Option<&Package>,
    company: &CompanySetting,
    error_message: &str,
    retry_url: Option<&str>,
    retry_label: Option<&str>,
) -> laravel::Result<Response> {
    let page = inertia::render(
        "Public/PaymentFallback",
        props! {
            invoice => serde_json::json!({
                "invoice_number": invoice.invoice_number,
                "billing_period_start": invoice.billing_period_start.to_string(),
                "billing_period_end": invoice.billing_period_end.to_string(),
                "total_amount": invoice.total_amount.to_string(),
                "due_date": invoice.due_date.to_string(),
                "status": invoice.status,
            }),
            masked_name => customer.masked_name(),
            package_name => package.map(|p| p.name.clone()).unwrap_or_else(|| "Internet".to_string()),
            company => serde_json::json!({
                "company_name": company.company_name,
                "company_phone": company.company_phone,
                "company_address": company.company_address,
            }),
            error_message => error_message,
            retry_url => retry_url,
            retry_label => retry_label,
        },
    );

    Ok(page
        .into_response()
        .with_header("cache-control", "no-store, private"))
}
