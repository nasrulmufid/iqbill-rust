use laravel::model::{BelongsToMany, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::numeric::Decimal;
use laravel::time::Timestamp;

use crate::models::{MikrotikRouter, Subscription};

#[model]
pub struct Package {
    pub id: i64,
    pub code: String,
    pub name: String,
    pub description: Option<String>,
    #[default]
    pub service_type: String,
    pub mikrotik_profile_name: String,
    pub speed_download_mbps: i32,
    pub speed_upload_mbps: i32,
    #[default]
    pub burst_enabled: bool,
    pub burst_limit_download: Option<String>,
    pub burst_limit_upload: Option<String>,
    pub burst_threshold_download: Option<String>,
    pub burst_threshold_upload: Option<String>,
    pub burst_time_download: Option<i32>,
    pub burst_time_upload: Option<i32>,
    pub priority: Option<i16>,
    pub min_limit_download: Option<String>,
    pub min_limit_upload: Option<String>,
    pub price: Decimal,
    #[default]
    pub tax_rate: Decimal,
    #[default]
    pub is_active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub subscriptions: HasMany<Subscription>,
    #[belongs_to_many(
        table = "mikrotik_router_package",
        foreign_join_key = "package_id",
        related_join_key = "mikrotik_router_id"
    )]
    pub routers: BelongsToMany<MikrotikRouter>,
}

impl Package {
    pub fn mikrotik_rate_limit(&self) -> String {
        let base = format!("{}M/{}M", self.speed_upload_mbps, self.speed_download_mbps);
        if !self.burst_enabled {
            return base;
        }

        let (Some(bl_up), Some(bl_down), Some(bt_up), Some(bt_down), Some(time_up), Some(time_down)) = (
            self.burst_limit_upload.as_deref(),
            self.burst_limit_download.as_deref(),
            self.burst_threshold_upload.as_deref(),
            self.burst_threshold_download.as_deref(),
            self.burst_time_upload,
            self.burst_time_download,
        ) else {
            return base;
        };

        let mut parts = vec![
            base,
            format!("{bl_up}/{bl_down}"),
            format!("{bt_up}/{bt_down}"),
            format!("{time_up}/{time_down}"),
        ];

        if let Some(priority) = self.priority {
            parts.push(priority.to_string());
            if let (Some(min_up), Some(min_down)) = (
                self.min_limit_upload.as_deref(),
                self.min_limit_download.as_deref(),
            ) {
                parts.push(format!("{min_up}/{min_down}"));
            }
        }

        parts.join(" ")
    }
}

#[factory(Package)]
pub struct PackageFactory;

impl PackageFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Package> {
        let code = format!("PKG-{}", fake.unique().number(1000..=9999));
        create!(Package {
            code: code.clone(),
            name: format!("Home Fiber {}", fake.word()),
            description: None::<String>,
            service_type: "pppoe",
            mikrotik_profile_name: format!("prof-{}", code.to_lowercase()),
            speed_download_mbps: 20,
            speed_upload_mbps: 10,
            burst_enabled: false,
            burst_limit_download: None::<String>,
            burst_limit_upload: None::<String>,
            burst_threshold_download: None::<String>,
            burst_threshold_upload: None::<String>,
            burst_time_download: None::<i32>,
            burst_time_upload: None::<i32>,
            priority: None::<i16>,
            min_limit_download: None::<String>,
            min_limit_upload: None::<String>,
            price: Decimal::from(150_000),
            tax_rate: Decimal::from(0),
            is_active: true,
        })
    }
}
