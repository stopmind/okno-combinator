use crate::{
    api::{ApiCtx, ApiResult},
    service::users::{Role, User, UserId},
};
use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Deserialize)]
pub struct NewUserRequest {
    id: UserId,
    username: Option<String>,
    first_name: String,
}

#[derive(Deserialize)]
pub struct NewNotificationRequest {
    title: String,
    body: String,
}

#[derive(Deserialize)]
pub struct TopQuery {
    #[serde(default)]
    offset: u32,
    #[serde(default)]
    count: u32,
}

#[derive(Deserialize)]
pub struct UpdateUserNamesRequest {
    username: Option<String>,
    first_name: String,
}

#[derive(Serialize)]
struct UserResponse {
    username: Option<String>,
    first_name: String,
    roles: BTreeSet<Role>,
    is_banned: bool,
    reputation: i32,
    bio: Option<String>,
    itch: Option<String>,
    youtube: Option<String>,
    tg_channel: Option<String>,
    soundcloud: Option<String>,
    bandcamp: Option<String>,
    github: Option<String>,
    boosty: Option<String>,
    site: Option<String>,
    respect: i32
}

impl From<User> for UserResponse {
    fn from(user: User) -> Self {
        Self {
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

pub async fn new_user(State(ctx): State<ApiCtx>, Json(request): Json<NewUserRequest>) -> ApiResult {
    ctx.users
        .create_user(
            request.id,
            request.username.as_deref(),
            request.first_name.as_str(),
        )
        .await?;
    Ok(StatusCode::OK.into_response())
}

pub async fn get_user(State(ctx): State<ApiCtx>, Path(id): Path<UserId>) -> ApiResult {
    let user = ctx.users.get_user(id).await?;
    Ok(Json(UserResponse::from(user)).into_response())
}

pub async fn delete_user(State(ctx): State<ApiCtx>, Path(id): Path<UserId>) -> ApiResult {
    ctx.users.delete_user(id).await?;
    Ok(StatusCode::OK.into_response())
}

pub async fn update_user_names(
    State(ctx): State<ApiCtx>,
    Path(id): Path<UserId>,
    Json(request): Json<UpdateUserNamesRequest>,
) -> ApiResult {
    ctx.users
        .update_user_names(id, request.username.as_deref(), request.first_name.as_str())
        .await?;
    Ok(StatusCode::OK.into_response())
}

pub async fn update_user_bio(
    State(ctx): State<ApiCtx>,
    Path(id): Path<UserId>,
    Json(bio): Json<Option<String>>,
) -> ApiResult {
    ctx.users.set_user_bio(id, bio.as_deref()).await?;
    Ok(StatusCode::OK.into_response())
}

pub async fn set_user_banned(
    State(ctx): State<ApiCtx>,
    Path(id): Path<UserId>,
    Json(banned): Json<bool>,
) -> ApiResult {
    let changed = ctx.users.set_user_banned(id, banned).await?;
    Ok(Json(changed).into_response())
}

pub async fn add_user_rep(
    State(ctx): State<ApiCtx>,
    Path(id): Path<UserId>,
    Json(points): Json<i32>,
) -> ApiResult {
    let new_points = ctx.users.add_user_rep(id, points).await?;
    Ok(Json(new_points).into_response())
}

pub async fn give_user_role(
    State(ctx): State<ApiCtx>,
    Path(id): Path<UserId>,
    Json(role): Json<Role>,
) -> ApiResult {
    let changed = ctx.users.give_user_role(id, role).await?;
    Ok(Json(changed).into_response())
}

pub async fn take_user_role(
    State(ctx): State<ApiCtx>,
    Path(id): Path<UserId>,
    Json(role): Json<Role>,
) -> ApiResult {
    let changed = ctx.users.take_user_role(id, role).await?;
    Ok(Json(changed).into_response())
}

pub async fn get_user_token(State(ctx): State<ApiCtx>, Path(id): Path<UserId>) -> ApiResult {
    if ctx.users.user_exists(id).await? {
        let token = ctx.users.create_token(id)?;
        Ok(token.into_response())
    } else {
        Ok(StatusCode::NOT_FOUND.into_response())
    }
}

pub async fn revoke_user_token(State(ctx): State<ApiCtx>, Path(id): Path<UserId>) -> ApiResult {
    if ctx.users.user_exists(id).await? {
        ctx.users.revoke_token(id);
        Ok(StatusCode::OK.into_response())
    } else {
        Ok(StatusCode::NOT_FOUND.into_response())
    }
}

pub async fn create_user_notification(
    State(ctx): State<ApiCtx>,
    Path(id): Path<UserId>,
    Json(request): Json<NewNotificationRequest>,
) -> ApiResult {
    ctx.users
        .send_notification(id, request.title.as_str(), request.body.as_str())
        .await?;
    Ok(StatusCode::OK.into_response())
}

pub async fn resolve_username(
    State(ctx): State<ApiCtx>,
    Path(username): Path<String>,
) -> ApiResult {
    let result = ctx.users.resolve_username(&username).await?;
    Ok(Json(result).into_response())
}

pub async fn resolve_first_name(
    State(ctx): State<ApiCtx>,
    Path(first_name): Path<String>,
) -> ApiResult {
    let result = ctx.users.resolve_first_name(&first_name).await?;
    Ok(Json(result).into_response())
}

pub async fn get_users_with_role(State(ctx): State<ApiCtx>, Path(role): Path<Role>) -> ApiResult {
    let users = ctx.users.get_users_with_role(role).await?;
    Ok(Json(users).into_response())
}

pub async fn get_users_count(State(ctx): State<ApiCtx>) -> ApiResult {
    let count = ctx.users.get_users_count().await?;
    Ok(Json(count).into_response())
}

pub async fn get_users_top(State(ctx): State<ApiCtx>, Query(query): Query<TopQuery>) -> ApiResult {
    let top = ctx.users.get_users_top(query.offset, query.count).await?;
    Ok(Json(top).into_response())
}

const MAX_USAGE: i32 = 3;

pub async fn add_respect_usage(
    State(ctx): State<ApiCtx>,
    Path(id): Path<UserId>
) -> ApiResult {
    let result = ctx.db.try_add_respect_usage(id, MAX_USAGE).await?;
    Ok(Json(result).into_response())
}

pub async fn add_disrespect_usage(
    State(ctx): State<ApiCtx>,
    Path(id): Path<UserId>
) -> ApiResult {
    let result = ctx.db.try_add_disrespect_usage(id, MAX_USAGE).await?;
    Ok(Json(result).into_response())
}

pub async fn respect_user(
    State(ctx): State<ApiCtx>,
    Path(id): Path<UserId>
) -> ApiResult {
    ctx.db.add_user_respect(id, 1).await?;
    Ok(StatusCode::OK.into_response())
}

pub async fn disrespect_user(
    State(ctx): State<ApiCtx>,
    Path(id): Path<UserId>
) -> ApiResult {
    ctx.db.add_user_respect(id, -1).await?;
    Ok(StatusCode::OK.into_response())
}