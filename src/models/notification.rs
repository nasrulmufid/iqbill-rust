use laravel::model::{BelongsTo, HasMany, model};
use laravel::time::Timestamp;

use crate::models::{Customer, Invoice, User};

#[model]
pub struct NotificationTemplate {
    pub id: i64,
    pub key: String,
    pub label: String,
    pub body_template: String,
    #[default]
    pub is_active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

pub struct DefaultTemplate {
    pub key: &'static str,
    pub label: &'static str,
    pub body_template: &'static str,
}

impl NotificationTemplate {
    pub fn defaults() -> &'static [DefaultTemplate] {
        &[
            DefaultTemplate {
                key: "invoice_created",
                label: "Invoice Issued (H-7)",
                body_template: "[{company_name}] Halo {customer_name}, tagihan internet paket {package} ({no_invoice}) sebesar {amount} telah terbit. Jatuh tempo: {due_date}. Bayar praktis via QRIS: {payment_link}",
            },
            DefaultTemplate {
                key: "reminder_h7",
                label: "Reminder H-7",
                body_template: "[{company_name}] Pengingat tagihan {no_invoice} paket {package} sebesar {amount}. Jatuh tempo: {due_date}. Klik untuk bayar: {payment_link}",
            },
            DefaultTemplate {
                key: "reminder_h3",
                label: "Reminder H-3",
                body_template: "[{company_name}] Halo {customer_name}, tagihan {no_invoice} ({package}) sebesar {amount} akan jatuh tempo pada {due_date}. Bayar cepat tanpa login: {payment_link}",
            },
            DefaultTemplate {
                key: "reminder_h1",
                label: "Reminder H-1 (Due Tomorrow)",
                body_template: "[{company_name}] PENTING: Tagihan {no_invoice} sebesar {amount} jatuh tempo besok ({due_date}). Segera selesaikan agar layanan tidak terisolir: {payment_link}",
            },
            DefaultTemplate {
                key: "payment_receipt",
                label: "Payment Receipt",
                body_template: "[{company_name}] Terima kasih {customer_name}! Pembayaran tagihan {no_invoice} ({package}) sebesar {amount} telah kami terima.",
            },
            DefaultTemplate {
                key: "service_isolated",
                label: "Automatic/Manual Isolation Notice",
                body_template: "[{company_name}] Layanan internet {pppoe_username} ({package}) sementara terisolir pada {isolir_date} karena tagihan {no_invoice} ({amount}) belum terbayar. Bayar sekarang untuk aktivasi otomatis: {payment_link}",
            },
            DefaultTemplate {
                key: "service_restored",
                label: "Service Restoration Notice",
                body_template: "[{company_name}] Layanan internet {pppoe_username} ({package}) untuk tagihan {no_invoice} telah aktif kembali. Terima kasih.",
            },
            DefaultTemplate {
                key: "ticket_updated",
                label: "Support Ticket Update",
                body_template: "[{company_name}] Halo {customer_name}, status tiket Anda {ticket_number} diperbarui menjadi: {ticket_status}.",
            },
        ]
    }
}

#[model]
pub struct WhatsappBroadcast {
    pub id: i64,
    pub created_by: Option<i64>,
    pub title: Option<String>,
    #[default]
    pub target_segment: String,
    pub segment_filters: Option<serde_json::Value>,
    pub template_key: Option<String>,
    pub message_body: String,
    #[default]
    pub dispatch_mode: String,
    #[default]
    pub delay_seconds: i32,
    #[default]
    pub total_recipients: i32,
    #[default]
    pub sent_count: i32,
    #[default]
    pub failed_count: i32,
    #[default]
    pub status: String,
    pub started_at: Option<Timestamp>,
    pub completed_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to(foreign_key = "created_by")]
    pub creator: BelongsTo<Option<User>>,
    #[has_many(foreign_key = "broadcast_id")]
    pub logs: HasMany<WhatsappNotificationLog>,
}

#[model]
pub struct WhatsappNotificationLog {
    pub id: i64,
    pub customer_id: i64,
    pub invoice_id: Option<i64>,
    pub broadcast_id: Option<i64>,
    pub template_type: String,
    pub recipient_phone: String,
    pub message_body: String,
    #[default]
    pub delivery_status: String,
    pub gateway_response: Option<String>,
    pub created_at: Option<Timestamp>,

    #[belongs_to]
    pub customer: BelongsTo<Customer>,
    #[belongs_to]
    pub invoice: BelongsTo<Option<Invoice>>,
    #[belongs_to]
    pub broadcast: BelongsTo<Option<WhatsappBroadcast>>,
}
