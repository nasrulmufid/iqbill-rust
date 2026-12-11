use laravel::model::update;
use laravel::queue::{Queueable, job};

use crate::models::{Customer, Invoice, Subscription, WhatsappBroadcast};
use crate::services::{gowa, mikrotik, system_health, telegram};

#[derive(Queueable)]
pub struct MikrotikProvisioningJob {
    pub subscription_id: i64,
    pub action: String,
    pub triggered_by: String,
}

#[job]
impl MikrotikProvisioningJob {
    pub async fn handle(self) -> laravel::Result<()> {
        let Some(mut sub) = Subscription::find(self.subscription_id).await? else {
            return Ok(());
        };

        let _ = mikrotik::provision_subscription(&mut sub, &self.action, &self.triggered_by).await?;
        Ok(())
    }
}

#[derive(Queueable)]
pub struct SendWhatsAppNotificationJob {
    pub customer_id: i64,
    pub template_key: String,
    pub invoice_id: Option<i64>,
}

#[job]
impl SendWhatsAppNotificationJob {
    pub async fn handle(self) -> laravel::Result<()> {
        let Some(customer) = Customer::find(self.customer_id).await? else {
            return Ok(());
        };
        let invoice = match self.invoice_id {
            Some(id) => Invoice::find(id).await?,
            None => None,
        };

        let _ =
            gowa::send_template_notification(&customer, &self.template_key, invoice.as_ref())
                .await?;
        Ok(())
    }
}

#[derive(Queueable)]
pub struct SendBulkWhatsAppMessageJob {
    pub broadcast_id: i64,
    pub phone: String,
    pub message: String,
}

#[job]
impl SendBulkWhatsAppMessageJob {
    pub async fn handle(self) -> laravel::Result<()> {
        let (ok, _) = gowa::send_message(&self.phone, &self.message).await;

        if let Some(mut bc) = WhatsappBroadcast::find(self.broadcast_id).await? {
            if ok {
                update!(bc { sent_count += 1 }).await?;
            } else {
                update!(bc { failed_count += 1 }).await?;
            }
        }

        Ok(())
    }
}

#[derive(Queueable)]
pub struct SendTelegramNotificationJob {
    pub message: String,
}

#[job]
impl SendTelegramNotificationJob {
    pub async fn handle(self) -> laravel::Result<()> {
        let _ = telegram::send_message(&self.message).await;
        Ok(())
    }
}

#[derive(Queueable)]
pub struct QueueWorkerHeartbeatJob;

#[job]
impl QueueWorkerHeartbeatJob {
    pub async fn handle(self) -> laravel::Result<()> {
        system_health::record_worker_heartbeat().await
    }
}
