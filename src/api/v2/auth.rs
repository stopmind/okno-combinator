use crate::{api::ApiCtx, service::users::UserId};
use axum::{
    extract::{FromRequestParts, OptionalFromRequestParts, Request, State},
    http::{StatusCode, request::Parts},
    middleware::Next,
    response::Response,
};
use axum_extra::extract::CookieJar;

pub const AUTH_TOKEN_COOKIE: &str = "oknoweb_auth_token";

#[derive(Copy, Clone)]
pub struct AuthInfo {
    pub user_id: UserId,
}

impl<S: Send + Sync> FromRequestParts<S> for AuthInfo {
    type Rejection = StatusCode;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Self::Rejection> {
        parts
            .extensions
            .get()
            .copied()
            .ok_or(StatusCode::UNAUTHORIZED)
    }
}

impl<S: Send + Sync> OptionalFromRequestParts<S> for AuthInfo {
    type Rejection = ();

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Option<Self>, Self::Rejection> {
        Ok(parts.extensions.get().copied())
    }
}

pub async fn auth(
    State(ctx): State<ApiCtx>,
    cookies: CookieJar,
    mut req: Request,
    next: Next,
) -> Response {
    if let Some(cookie) = cookies.get(AUTH_TOKEN_COOKIE) {
        let token = cookie.value();
        if let Ok(user_id) = ctx.users.auth_user(token) {
            req.extensions_mut().insert(AuthInfo { user_id });
        }
    };

    next.run(req).await
}
