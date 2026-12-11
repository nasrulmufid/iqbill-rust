use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::models::{
    CompanySetting, Customer, Invoice, InvoicePolicy, Package, Payment, Subscription, User,
};

pub async fn show(
    Authenticated(user): Authenticated<User>,
    invoice: Invoice,
) -> laravel::Result<Page> {
    user.authorize(InvoicePolicy::view, &invoice).await?;

    let customer = Customer::find_or_fail(invoice.customer_id).await?;
    let subscription = Subscription::find_or_fail(invoice.subscription_id).await?;
    let package = Package::find_or_fail(subscription.package_id).await?;
    let company = CompanySetting::current().await?;
    let latest_payment = Payment::query()
        .filter(Payment::invoice_id.eq(invoice.id))
        .order_by(Payment::id.desc())
        .first()
        .await?;

    Ok(inertia::render(
        "Portal/Invoices/Print",
        props! {
            invoice => serde_json::json!({
                "id": invoice.id,
                "invoice_number": invoice.invoice_number,
                "billing_period_start": invoice.billing_period_start.to_string(),
                "billing_period_end": invoice.billing_period_end.to_string(),
                "subtotal": invoice.subtotal.to_string(),
                "tax_amount": invoice.tax_amount.to_string(),
                "gateway_fee_charged": invoice.gateway_fee_charged.to_string(),
                "total_amount": invoice.total_amount.to_string(),
                "status": invoice.status,
                "due_date": invoice.due_date.to_string(),
                "paid_at": invoice.paid_at.map(|t| t.to_string()),
            }),
            customer => serde_json::json!({
                "full_name": customer.full_name,
                "customer_code": customer.customer_code,
                "phone_whatsapp": customer.phone_whatsapp,
                "installation_address": customer.installation_address,
            }),
            service => serde_json::json!({
                "service_username": subscription.service_username,
                "package_name": package.name,
                "speed_label": format!("{}M / {}M", package.speed_download_mbps, package.speed_upload_mbps),
            }),
            latest_payment => latest_payment.map(|p| serde_json::json!({
                "payment_code": p.payment_code,
                "gateway": p.gateway,
                "status": p.status,
                "paid_at": p.paid_at.map(|t| t.to_string()),
            })),
            company => serde_json::json!({
                "company_name": company.company_name,
                "company_phone": company.company_phone,
                "company_address": company.company_address,
            }),
        },
    ))
}
