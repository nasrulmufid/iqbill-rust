use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;

use crate::models::{CompanySetting, NotificationTemplate};

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateTemplateForm {
    #[validate(required, max_length(120))]
    pub label: String,
    #[validate(required, max_length(3000))]
    pub body_template: String,
    #[serde(default = "default_true")]
    pub is_active: bool,
}

fn default_true() -> bool {
    true
}

pub async fn index() -> laravel::Result<Page> {
    if NotificationTemplate::query().count().await? == 0 {
        for d in NotificationTemplate::defaults() {
            let _ = create!(NotificationTemplate {
                key: d.key,
                label: d.label,
                body_template: d.body_template,
                is_active: true,
            })
            .await;
        }
    }

    let templates = NotificationTemplate::query()
        .order_by(NotificationTemplate::id.asc())
        .get()
        .await?;
    let company = CompanySetting::current().await?;

    Ok(inertia::render(
        "Admin/Whatsapp/Templates",
        props! {
            templates,
            company_name => company.company_name,
        },
    ))
}

pub async fn update(
    mut template: NotificationTemplate,
    Valid(form): Valid<UpdateTemplateForm>,
) -> laravel::Result<Redirect> {
    update!(template {
        label: form.label.trim(),
        body_template: form.body_template.trim(),
        is_active: form.is_active,
    })
    .await?;

    inertia::flash("toast", format!("Template '{}' updated.", template.key))?;
    Ok(redirect!(index))
}
