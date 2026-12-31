use laravel::auth::RequestGuard;
use laravel::container::singleton;
use laravel::model::update;
use laravel::prelude::*;

use crate::models::{PersonalAccessToken, User};

#[singleton]
pub struct ApiTokens;

impl RequestGuard for ApiTokens {
    type User = User;

    async fn user(&self, request: &Request) -> laravel::Result<Option<User>> {
        let Some(plain_token) = request.bearer_token() else {
            return Ok(None);
        };

        let Some(mut token) = PersonalAccessToken::find_valid(plain_token).await? else {
            return Ok(None);
        };

        let Some(user) = User::find(token.user_id).await? else {
            return Ok(None);
        };

        if !user.is_active || user.requires_initial_password_change() {
            return Ok(None);
        }

        let now = laravel::now().timestamp();
        let should_touch = token
            .last_used_at
            .is_none_or(|last| now.as_second() - last.as_second() >= 60);
        if should_touch {
            let _ = update!(token {
                last_used_at: Some(now),
            })
            .await;
        }

        Ok(Some(user))
    }
}
