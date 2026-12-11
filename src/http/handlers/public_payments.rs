use laravel::inertia::{self, props};
use laravel::prelude::*;

use crate::models::{CompanySetting, Customer, Invoice, InvoiceStatus, Package, Subscription};
use crate::services::sumopod;

pub async fn show(Params(public_token): Params<String>) -> laravel::Result<Response> {
    let Some(invoice) = Invoice::query()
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
                package_name => package.map(|p| p.name).unwrap_or_else(|| "Internet".to_string()),
                company_name => company.company_name,
            },
        );
        return Ok(page
            .into_response()
            .with_header("cache-control", "no-store, private"));
    }

    match sumopod::get_or_create_active_session(&invoice).await {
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
        ),
        Err(err) => render_fallback(&invoice, &customer, package.as_ref(), &company, &err),
    }
}

fn render_fallback(
    invoice: &Invoice,
    customer: &Customer,
    package: Option<&Package>,
    company: &CompanySetting,
    error_message: &str,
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
        },
    );

    Ok(page
        .into_response()
        .with_header("cache-control", "no-store, private"))
}
