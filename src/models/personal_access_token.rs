use laravel::model::{BelongsTo, create, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use sha2::{Digest, Sha256};

use crate::models::User;

#[model]
pub struct PersonalAccessToken {
    pub id: i64,
    pub user_id: i64,
    pub name: String,
    #[serde(skip)]
    pub token_hash: String,
    pub last_used_at: Option<Timestamp>,
    pub expires_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
}

impl PersonalAccessToken {
    pub fn hash_plain_token(token: &str) -> String {
        let digest = Sha256::digest(token.as_bytes());
        digest.iter().map(|b| format!("{b:02x}")).collect()
    }

    pub fn is_expired(&self) -> bool {
        self.expires_at.is_some_and(|exp| exp <= laravel::now().timestamp())
    }

    pub async fn issue(user: &User, device_name: &str) -> laravel::Result<(Self, String)> {
        let plain_token = format!("iqb_{}", laravel::str::random(56));
        let token_hash = Self::hash_plain_token(&plain_token);
        let clean_name = {
            let trimmed = device_name.trim();
            if trimmed.is_empty() {
                "IQ Bill Mobile".to_string()
            } else {
                trimmed.chars().take(120).collect()
            }
        };
        let expires_at = laravel::now().plus(90.days()).timestamp();

        let record = create!(PersonalAccessToken {
            user_id: user.id,
            name: clean_name,
            token_hash,
            last_used_at: Some(laravel::now().timestamp()),
            expires_at: Some(expires_at),
        })
        .await?;

        Ok((record, plain_token))
    }

    pub async fn find_valid(plain_token: &str) -> laravel::Result<Option<Self>> {
        let trimmed = plain_token.trim();
        if trimmed.is_empty() {
            return Ok(None);
        }

        let hash = Self::hash_plain_token(trimmed);
        let Some(record) = Self::query().filter(Self::token_hash.eq(hash)).first().await? else {
            return Ok(None);
        };

        if record.is_expired() {
            return Ok(None);
        }

        Ok(Some(record))
    }

    pub async fn revoke_plain_token(plain_token: &str) -> laravel::Result<()> {
        let trimmed = plain_token.trim();
        if trimmed.is_empty() {
            return Ok(());
        }

        let hash = Self::hash_plain_token(trimmed);
        if let Some(record) = Self::query().filter(Self::token_hash.eq(hash)).first().await? {
            record.delete().await?;
        }

        Ok(())
    }
}
