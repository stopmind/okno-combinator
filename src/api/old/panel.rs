use crate::{
    api::{
        ApiCtx, ApiResult,
        submit::{SubmissionResponse, format_cover_image},
        utils,
    },
    db::{
        DbResult, SubmissionStatus,
        users::{EditField, EditRequest},
    },
    model::users::{Role, UserId},
};
use axum::{
    Json, Router,
    extract::{Path, Request, State},
    http::{StatusCode, header},
    middleware,
    middleware::Next,
    response::{IntoResponse, Response},
    routing::{delete, get, post},
};
use axum_extra::extract::{
    CookieJar,
    cookie::{Cookie, SameSite},
};
use chrono::NaiveDate;
use futures::{StreamExt, TryStreamExt, stream};
use log::error;
use serde::{Deserialize, Serialize};

const TOKEN_COOKIE: &str = "oknoweb_panel_token";

pub async fn auth(
    State(ctx): State<ApiCtx>,
    cookies: CookieJar,
    req: Request,
    next: Next,
) -> Response {
    let Some(cookie) = cookies.get(TOKEN_COOKIE) else {
        return StatusCode::BAD_REQUEST.into_response();
    };

    let user_id = match ctx.users.auth_user(cookie.value()) {
        Ok(user_id) => user_id,
        Err(err) => {
            error!("auth error: {err}");
            return StatusCode::BAD_REQUEST.into_response();
        }
    };

    let user = match ctx.users.get_user(user_id).await {
        Ok(user) => user,
        Err(err) => {
            error!("failed to get user, in auth: {err}");
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    };

    if user.roles.contains(&Role::SubmitModerator) {
        next.run(req).await
    } else {
        StatusCode::UNAUTHORIZED.into_response()
    }
}

#[rustfmt::skip]
pub fn scheme(ctx: ApiCtx) -> Router<ApiCtx> {
    Router::new()
        .route("/check_login", get(async || StatusCode::OK))
        .route("/submissions", get(get_submissions))
        .route("/submissions/{id}", delete(delete_submission))
        .route("/submissions/{id}/reject", post(reject_submission))
        .route("/submissions/{id}/pend", post(pend_submission))
        .route("/submissions/{id}/edit", post(edit_submission))
        .route("/submissions/{id}/reviews", post(review_submission))
        .route("/submissions/{id}/reviews/{review_id}/delete", post(delete_submission_review))
        .route("/gamejams", post(add_gamejam))
        .route("/gamejams/{id}/content", post(set_gamejam_content))
        .route("/community/content", post(add_community_content))
        .route("/community/content/{id}/remove", post(remove_community_content))
        .route("/tags", post(create_tag))
        .route("/tags/{id}/edit", post(edit_tag))
        .route("/tags/{id}/delete", post(delete_tag))
        .route("/tags/categories", post(create_category))
        .route("/tags/categories/", post(create_category))
        .route("/tags/categories/{id}/edit", post(edit_category))
        .route("/tags/categories/{id}/delete", post(delete_category))
        .route("/edit_requests", get(get_edit_requests))
        .route("/edit_requests/{id}/reject", post(reject_edit_request))
        .route("/edit_requests/{id}/approve", post(approve_edit_request))
        .layer(middleware::from_fn_with_state(ctx, auth))
        .route("/login", post(login))
}

#[derive(Serialize)]
struct LoginResponse {
    is_moderator: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct EditRequestResponse {
    id: i32,
    user_id: UserId,
    field: EditField,
    value: Option<String>,
}

impl From<EditRequest> for EditRequestResponse {
    fn from(value: EditRequest) -> Self {
        Self {
            id: value.id,
            user_id: value.user_id,
            field: value.field,
            value: value.value,
        }
    }
}

async fn login(State(ctx): State<ApiCtx>, Json(token): Json<String>) -> ApiResult {
    let user_id = ctx.users.auth_user(&token)?;
    let user = ctx.db.get_user(user_id).await?;

    let cookie = Cookie::build((TOKEN_COOKIE, token.clone()))
        .http_only(true)
        .same_site(SameSite::Strict)
        .secure(true)
        .to_string();
    let response = LoginResponse {
        is_moderator: user.roles.contains(&Role::SubmitModerator),
    };

    Ok(([(header::SET_COOKIE, cookie)], Json(response)).into_response())
}

async fn get_submissions(State(ctx): State<ApiCtx>) -> ApiResult {
    let submissions = ctx.db.get_submissions_with_tags().await?;
    let model: Vec<_> = stream::iter(submissions)
        .then(async |base| -> DbResult<SubmissionResponse> {
            Ok(SubmissionResponse {
                cover_image: format_cover_image(base.base.id),
                base,
            })
        })
        .try_collect()
        .await?;

    Ok(Json(model).into_response())
}

#[derive(Deserialize)]
struct RejectRequest {
    reason: String,
}

async fn reject_submission(
    State(ctx): State<ApiCtx>,
    Path(id): Path<i32>,
    Json(payload): Json<RejectRequest>,
) -> ApiResult {
    ctx.db
        .set_submission_status(id, SubmissionStatus::Rejected)
        .await?;
    let sub = ctx.db.get_submission(id).await?;

    if let Some(owner) = sub.user_id {
        let title = format!("Сабмит {} отклонен.", sub.name);
        ctx.users
            .send_notification(owner, &title, &payload.reason)
            .await?;
    }

    Ok(StatusCode::OK.into_response())
}

async fn delete_submission(State(ctx): State<ApiCtx>, Path(id): Path<i32>) -> ApiResult {
    ctx.db.delete_submission(id).await?;
    Ok(StatusCode::OK.into_response())
}

async fn pend_submission(State(ctx): State<ApiCtx>, Path(id): Path<i32>) -> ApiResult {
    ctx.db
        .set_submission_status(id, SubmissionStatus::Verified)
        .await?;

    let sub = ctx.db.get_submission(id).await?;
    if let Some(owner) = sub.user_id {
        let title = format!("Сабмит {} был одобрен!", sub.name);
        let body = "Поздравляем, ваш сабмит был одобрен!";
        ctx.users.send_notification(owner, &title, body).await?;
    }

    Ok(StatusCode::OK.into_response())
}

#[derive(Deserialize)]
struct EditSubmissionRequest {
    pub name: String,
    pub link: String,
    #[serde(rename = "additionalInfo")]
    pub additional_info: Option<String>,
    pub author: String,
    pub tags: Vec<String>,
    pub date: NaiveDate,
    pub author_id: Option<UserId>,
}

async fn edit_submission(
    State(ctx): State<ApiCtx>,
    Path(id): Path<i32>,
    Json(request): Json<EditSubmissionRequest>,
) -> ApiResult {
    ctx.subs
        .edit_submission(
            id,
            &request.name,
            &request.link,
            &request.author,
            request.additional_info.as_deref(),
            request.date,
            request.tags.iter().map(String::as_str),
            request.author_id,
        )
        .await?;

    Ok(StatusCode::OK.into_response())
}

#[derive(Deserialize)]
struct ReviewRequest {
    author: String,
    link: String,
    rating: i32,
}

async fn review_submission(
    State(ctx): State<ApiCtx>,
    Path(id): Path<i32>,
    Json(request): Json<ReviewRequest>,
) -> ApiResult {
    ctx.db
        .create_submission_review(id, &request.author, &request.link, request.rating)
        .await?;
    Ok(StatusCode::OK.into_response())
}

async fn delete_submission_review(
    State(ctx): State<ApiCtx>,
    Path((_, id)): Path<(i32, i32)>,
) -> ApiResult {
    ctx.db.delete_submission_review(id).await?;
    Ok(StatusCode::OK.into_response())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GameJamPayload {
    start_date: NaiveDate,
    end_date: NaiveDate,
    link: String,
    content: Vec<String>,
}

async fn add_gamejam(State(ctx): State<ApiCtx>, Json(payload): Json<GameJamPayload>) -> ApiResult {
    let name = payload.link.trim_prefix("https://itch.io/jam/");
    let title = utils::get_title_from_meta(&ctx.client, payload.link.parse()?).await?;
    let id = ctx
        .db
        .create_gamejam(
            name,
            &title,
            &payload.link,
            payload.start_date,
            payload.end_date,
        )
        .await?;

    ctx.db.set_gamejam_content(id, &payload.content).await?;

    Ok((StatusCode::OK, Json(id)).into_response())
}

async fn set_gamejam_content(
    State(ctx): State<ApiCtx>,
    Path(name): Path<String>,
    Json(content_names): Json<Vec<String>>,
) -> ApiResult {
    let id = ctx.db.get_gamejam_id_from_name(&name).await?;
    ctx.db.set_gamejam_content(id, &content_names).await?;
    Ok(StatusCode::OK.into_response())
}

#[derive(Deserialize)]
struct CommunityContentPayload {
    pub link: String,
    pub author: String,
    pub label: String,
    pub description: String,
}

async fn add_community_content(
    State(ctx): State<ApiCtx>,
    Json(payload): Json<CommunityContentPayload>,
) -> ApiResult {
    let name = format!("{}-{}", payload.author, payload.label.replace(' ', "-")).to_lowercase();
    ctx.db
        .add_community_content(
            &name,
            &payload.link,
            &payload.author,
            &payload.label,
            &payload.description,
        )
        .await?;
    Ok(Json(name).into_response())
}

async fn remove_community_content(
    State(ctx): State<ApiCtx>,
    Path(name): Path<String>,
) -> ApiResult {
    ctx.db.remove_community_content(&name).await?;
    Ok(StatusCode::OK.into_response())
}

#[derive(Deserialize)]
struct TagRequest {
    tag: String,
    category: String,
}

async fn create_tag(State(ctx): State<ApiCtx>, Json(request): Json<TagRequest>) -> ApiResult {
    ctx.db.create_tag(&request.tag, &request.category).await?;
    Ok(StatusCode::OK.into_response())
}

async fn edit_tag(
    State(ctx): State<ApiCtx>,
    Path(tag): Path<String>,
    Json(request): Json<TagRequest>,
) -> ApiResult {
    ctx.db
        .edit_tag(&tag, &request.tag, &request.category)
        .await?;
    Ok(StatusCode::OK.into_response())
}

async fn delete_tag(State(ctx): State<ApiCtx>, Path(tag): Path<String>) -> ApiResult {
    ctx.db.delete_tag(&tag).await?;
    Ok(StatusCode::OK.into_response())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CategoryRequest {
    category: String,
    panel_only: bool,
    order: i32,
}

async fn create_category(
    State(ctx): State<ApiCtx>,
    Json(request): Json<CategoryRequest>,
) -> ApiResult {
    ctx.db
        .create_tag_category(&request.category, request.panel_only, request.order)
        .await?;
    Ok(StatusCode::OK.into_response())
}

async fn edit_category(
    State(ctx): State<ApiCtx>,
    Path(category): Path<String>,
    Json(request): Json<CategoryRequest>,
) -> ApiResult {
    ctx.db
        .edit_tag_category(
            &category,
            &request.category,
            request.panel_only,
            request.order,
        )
        .await?;
    Ok(StatusCode::OK.into_response())
}

async fn delete_category(State(ctx): State<ApiCtx>, Path(category): Path<String>) -> ApiResult {
    ctx.db.delete_tag_category(&category).await?;
    Ok(StatusCode::OK.into_response())
}

async fn get_edit_requests(State(ctx): State<ApiCtx>) -> ApiResult {
    let data = ctx.users.get_all_edit_requests().await?;
    let response: Vec<_> = data.into_iter().map(EditRequestResponse::from).collect();
    Ok(Json(response).into_response())
}

async fn approve_edit_request(State(ctx): State<ApiCtx>, Path(id): Path<i32>) -> ApiResult {
    ctx.users.approve_edit_request(id).await?;
    Ok(StatusCode::OK.into_response())
}

async fn reject_edit_request(State(ctx): State<ApiCtx>, Path(id): Path<i32>) -> ApiResult {
    ctx.users.reject_edit_request(id).await?;
    Ok(StatusCode::OK.into_response())
}
