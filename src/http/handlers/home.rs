use laravel::auth::Auth;
use laravel::prelude::*;

use crate::http::handlers::{admin, auth, portal};
use crate::models::User;

pub async fn show(auth: Auth<User>) -> laravel::Result<Redirect> {
    let Some(user) = auth.user().await? else {
        return Ok(redirect!(auth::sessions::create));
    };

    if user.requires_initial_password_change() {
        return Ok(redirect!(auth::initial_passwords::edit));
    }

    if user.role.is_staff() {
        return Ok(redirect!(admin::dashboard::show));
    }

    Ok(redirect!(portal::dashboard::show))
}
