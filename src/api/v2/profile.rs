use crate::{
    api::{
        ApiCtx, ApiResult,
        v2::auth::{AUTH_TOKEN_COOKIE, AuthInfo},
    },
    service::users::{AvatarImage, EditUser, Role, User, UserId},
};
use axum::{
    Json, body,
    extract::{FromRequest, Path, Request, State},
    http::{StatusCode, header},
    response::IntoResponse,
};
use axum_extra::extract::cookie::{Cookie, SameSite};
use log::error;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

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
    pub respect: i32,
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
            respect: user.respect,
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

impl<S: Send + Sync> FromRequest<S> for AvatarImage {
    type Rejection = StatusCode;

    async fn from_request(req: Request, _: &S) -> Result<Self, Self::Rejection> {
        let content_type = req.headers().get(header::CONTENT_TYPE);
        if matches!(content_type, Some(val) if val == "image/jpeg") {
            let data = body::to_bytes(req.into_body(), 10 * 1024 * 1024)
                .await
                .map_err(|_| StatusCode::PAYLOAD_TOO_LARGE)?;
            Ok(AvatarImage {
                inner: data.to_vec(),
            })
        } else {
            Err(StatusCode::UNSUPPORTED_MEDIA_TYPE)
        }
    }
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

async fn response_card(ctx: ApiCtx, id: UserId) -> ApiResult {
    let card = ctx.users.get_user_card(id).await?;
    Ok(([(header::CONTENT_TYPE, "image/jpeg")], card.inner).into_response())
}

pub async fn get_user_card(State(ctx): State<ApiCtx>, Path(id): Path<UserId>) -> ApiResult {
    response_card(ctx, id).await
}

pub async fn get_my_card(State(ctx): State<ApiCtx>, auth: AuthInfo) -> ApiResult {
    response_card(ctx, auth.user_id).await
}

async fn response_user_avatar(ctx: ApiCtx, user_id: UserId) -> ApiResult {
    if let Some(data) = ctx.users.get_user_avatar(user_id).await? {
        return Ok(([(header::CONTENT_TYPE, "image/jpeg")], data.inner).into_response());
    }

    Ok(StatusCode::NOT_FOUND.into_response())
}

pub async fn get_user_avatar(State(ctx): State<ApiCtx>, Path(id): Path<UserId>) -> ApiResult {
    response_user_avatar(ctx, id).await
}

pub async fn get_my_avatar(State(ctx): State<ApiCtx>, auth: AuthInfo) -> ApiResult {
    response_user_avatar(ctx, auth.user_id).await
}

pub async fn set_my_avatar(
    State(ctx): State<ApiCtx>,
    auth: AuthInfo,
    avatar: AvatarImage,
) -> ApiResult {
    ctx.users.set_user_avatar(auth.user_id, avatar).await?;
    Ok(StatusCode::OK.into_response())
}

pub async fn delete_my_avatar(State(ctx): State<ApiCtx>, auth: AuthInfo) -> ApiResult {
    ctx.users.delete_user_avatar(auth.user_id).await?;
    Ok(StatusCode::OK.into_response())
}
