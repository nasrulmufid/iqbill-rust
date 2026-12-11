use laravel::auth::policy;
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Customer, Subscription, User};

#[model]
pub struct Ticket {
    pub id: i64,
    pub ticket_number: String,
    pub customer_id: i64,
    pub subscription_id: Option<i64>,
    #[default]
    pub category: String,
    #[default]
    pub priority: String,
    pub subject: String,
    pub description: String,
    #[default]
    pub status: String,
    pub assigned_to_user_id: Option<i64>,
    pub resolution_notes: Option<String>,
    pub resolved_at: Option<Timestamp>,
    pub closed_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub customer: BelongsTo<Customer>,
    #[belongs_to]
    pub subscription: BelongsTo<Option<Subscription>>,
    #[belongs_to(foreign_key = "assigned_to_user_id")]
    pub assigned_to: BelongsTo<Option<User>>,
    #[has_many]
    pub replies: HasMany<TicketReply>,
}

#[model]
pub struct TicketReply {
    pub id: i64,
    pub ticket_id: i64,
    pub user_id: i64,
    pub message: String,
    #[default]
    pub is_internal_note: bool,
    pub created_at: Option<Timestamp>,

    #[belongs_to]
    pub ticket: BelongsTo<Ticket>,
    #[belongs_to]
    pub user: BelongsTo<User>,
}

pub struct TicketPolicy;

#[policy]
impl TicketPolicy {
    pub async fn view(user: &User, ticket: &Ticket) -> laravel::Result<bool> {
        if !user.is_active {
            return Ok(false);
        }

        if user.role.is_staff() {
            return Ok(true);
        }

        let customer = Customer::query()
            .filter(Customer::user_id.eq(user.id))
            .first()
            .await?;

        Ok(customer.is_some_and(|c| c.id == ticket.customer_id))
    }

    pub async fn reply(user: &User, ticket: &Ticket) -> laravel::Result<bool> {
        Self::view(user, ticket).await
    }
}

#[factory(Ticket)]
pub struct TicketFactory;

impl TicketFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Ticket> {
        let num = fake.unique().number(10000..=99999);
        create!(Ticket {
            ticket_number: format!("TKT-202612-{num}"),
            customer: Customer::factory(),
            subscription_id: None::<i64>,
            category: "gangguan",
            priority: "medium",
            subject: "Koneksi internet lambat",
            description: "Kecepatan turun sejak pagi.",
            status: "open",
            assigned_to_user_id: None::<i64>,
            resolution_notes: None::<String>,
            resolved_at: None::<Timestamp>,
            closed_at: None::<Timestamp>,
        })
    }
}
