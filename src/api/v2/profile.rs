use crate::{
    api::{ApiCtx, ApiResult},
    service::users::{EditUser, Role, User, UserId},
};
use axum::{
    Json,
    extract::{FromRequestParts, OptionalFromRequestParts, Path, Request, State},
    http::{StatusCode, header, request::Parts},
    middleware::Next,
    response::{IntoResponse, Response},
};
use axum_extra::extract::{
    CookieJar,
    cookie::{Cookie, SameSite},
};
use log::error;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

const AUTH_TOKEN_COOKIE: &str = "oknoweb_auth_token";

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

#[derive(Serialize)]
struct UserProfileResponse {
    pub id: UserId,
    pub username: Option<String>,
    pub first_name: String,
    pub roles: BTreeSet<Role>,
    pub is_banned: bool,
    pub reputation: i32,
    pub bio: Option<String>,
    pub itch: Option<String>,
    pub youtube: Option<String>,
    pub tg_channel: Option<String>,
    pub soundcloud: Option<String>,
    pub bandcamp: Option<String>,
    pub github: Option<String>,
    pub boosty: Option<String>,
    pub site: Option<String>,
    pub respect: i32
}

impl UserProfileResponse {
    fn from_user(id: UserId, user: User) -> Self {
        Self {
            id,
            username: user.username,
            first_name: user.first_name,
            roles: user.roles,
            is_banned: user.is_banned,
            reputation: user.reputation,
            bio: user.bio,
            itch: user.itch,
            youtube: user.youtube,
            tg_channel: user.tg_channel,
            soundcloud: user.soundcloud,
            bandcamp: user.bandcamp,
            github: user.github,
            boosty: user.boosty,
            site: user.site,
            respect: user.respect
        }
    }
}

#[derive(Deserialize)]
pub struct UserEditRequest {
    bio: Option<String>,
    itch: Option<String>,
    youtube: Option<String>,
    tg_channel: Option<String>,
    soundcloud: Option<String>,
    bandcamp: Option<String>,
    github: Option<String>,
    boosty: Option<String>,
    site: Option<String>,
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

pub async fn login(State(ctx): State<ApiCtx>, Json(token): Json<String>) -> ApiResult {
    if let Err(err) = ctx.users.auth_user(&token) {
        error!("failed to auth user: {err}");
        return Ok(StatusCode::UNAUTHORIZED.into_response());
    }

    let cookie = Cookie::build((AUTH_TOKEN_COOKIE, token.clone()))
        .http_only(true)
        .same_site(SameSite::Strict)
        .secure(true)
        .to_string();

    Ok([(header::SET_COOKIE, cookie)].into_response())
}

pub async fn get_my_profile(State(ctx): State<ApiCtx>, auth: AuthInfo) -> ApiResult {
    let id = auth.user_id;
    let user = ctx.users.get_user(id).await?;
    let response = UserProfileResponse::from_user(id, user);
    Ok(Json(response).into_response())
}

pub async fn update_my_profile(
    State(ctx): State<ApiCtx>,
    auth: AuthInfo,
    Json(request): Json<UserEditRequest>,
) -> ApiResult {
    ctx.users
        .update_user(
            auth.user_id,
            EditUser {
                bio: request.bio,
                itch: request.itch,
                youtube: request.youtube,
                tg_channel: request.tg_channel,
                soundcloud: request.soundcloud,
                bandcamp: request.bandcamp,
                github: request.github,
                boosty: request.boosty,
                site: request.site,
            },
        )
        .await?;

    Ok(StatusCode::OK.into_response())
}

pub async fn get_user_profile(State(ctx): State<ApiCtx>, Path(id): Path<UserId>) -> ApiResult {
    let user = ctx.users.get_user(id).await?;
    let response = UserProfileResponse::from_user(id, user);
    Ok(Json(response).into_response())
}
