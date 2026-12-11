use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::numeric::Decimal;
use laravel::time::Timestamp;

use crate::models::{Invoice, Subscription, Ticket, User, WhatsappNotificationLog};

#[model]
pub struct Customer {
    pub id: i64,
    pub user_id: Option<i64>,
    pub customer_code: String,
    pub full_name: String,
    pub nik_npwp: Option<String>,
    pub phone_whatsapp: String,
    pub email: Option<String>,
    pub installation_address: String,
    pub latitude: Option<Decimal>,
    pub longitude: Option<Decimal>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
    #[has_many]
    pub subscriptions: HasMany<Subscription>,
    #[has_many]
    pub invoices: HasMany<Invoice>,
    #[has_many]
    pub tickets: HasMany<Ticket>,
    #[has_many]
    pub whatsapp_logs: HasMany<WhatsappNotificationLog>,
}

impl Customer {
    pub fn masked_name(&self) -> String {
        self.full_name
            .split_whitespace()
            .map(|word| {
                let mut chars = word.chars();
                match chars.next() {
                    Some(first) => {
                        let rest_len = chars.count();
                        if rest_len == 0 {
                            first.to_string()
                        } else {
                            format!("{first}{}", "*".repeat(rest_len.min(4)))
                        }
                    }
                    None => String::new(),
                }
            })
            .collect::<Vec<_>>()
            .join(" ")
    }
}

#[factory(Customer)]
pub struct CustomerFactory;

impl CustomerFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Customer> {
        let num = fake.unique().number(10000..=99999);
        create!(Customer {
            user_id: None::<i64>,
            customer_code: format!("CUST-{num}"),
            full_name: fake.name(),
            nik_npwp: None::<String>,
            phone_whatsapp: format!("62812{num}00"),
            email: Some(fake.unique().email()),
            installation_address: "Jl. Merdeka No. 10, Jakarta",
            latitude: None::<Decimal>,
            longitude: None::<Decimal>,
        })
    }
}
