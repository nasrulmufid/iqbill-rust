use laravel::auth::Auth;
use laravel::http::{Next, Request, Response, middleware};
use laravel::prelude::*;

use crate::http::handlers::auth::{initial_passwords, sessions};
use crate::models::{User, UserRole};

#[middleware]
pub async fn ensure_user_is_active(
    auth: Auth<User>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    if let Some(user) = auth.user().await?
        && !user.is_active
    {
        auth.logout().await?;

        if request.expects_json() {
            return Err(laravel::abort_with(403, "Account is inactive."));
        }

        return Ok(redirect!(sessions::create)
            .with("status", "Your account is inactive.")
            .into_response());
    }

    Ok(next.run(request).await)
}

#[middleware]
pub async fn ensure_password_changed(
    auth: Auth<User>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    if let Some(user) = auth.user().await?
        && user.requires_initial_password_change()
    {
        if request.expects_json() {
            return Err(laravel::abort_with(
                403,
                "Initial Super Admin password change is required before continuing.",
            ));
        }

        return Ok(redirect!(initial_passwords::edit).into_response());
    }

    Ok(next.run(request).await)
}

#[middleware]
pub async fn ensure_roles(
    auth: Auth<User>,
    request: Request,
    next: Next,
    allowed: &'static [UserRole],
) -> laravel::Result<Response> {
    let user = auth.user().await?;

    laravel::abort_unless(
        user.is_some_and(|u| u.is_active && u.has_role(allowed)),
        403,
    )?;

    Ok(next.run(request).await)
}

#[middleware]
pub async fn security_headers(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;

    let headers = response.headers_mut();
    headers.insert("x-frame-options", "SAMEORIGIN".parse().expect("valid header"));
    headers.insert(
        "x-content-type-options",
        "nosniff".parse().expect("valid header"),
    );
    headers.insert(
        "referrer-policy",
        "strict-origin-when-cross-origin"
            .parse()
            .expect("valid header"),
    );
    headers.insert(
        "permissions-policy",
        "camera=(), microphone=(), geolocation=(self)"
            .parse()
            .expect("valid header"),
    );

    response
}
