use crate::{
    api::{ApiCtx, ApiResult, utils, v2::auth::AuthInfo},
    db::{Order, SubmissionStatus, SubmissionWithTags},
    service::{itch_data::is_itch_url, submissions::Rate, users::UserId},
};
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
};
use chrono::NaiveDate;
use log::error;
use serde::{Deserialize, Serialize};
use serde_qs::axum::QsQuery;
use url::Url;

#[derive(Deserialize, Copy, Clone, Default)]
#[serde(rename_all = "camelCase")]
enum SubmissionsQuerySort {
    #[default]
    None,
    DateAsc,
    DateDesc,
}

impl From<SubmissionsQuerySort> for Option<Order> {
    fn from(value: SubmissionsQuerySort) -> Self {
        use SubmissionsQuerySort::*;
        match value {
            None => Option::None,
            DateAsc => Some(Order::Asc),
            DateDesc => Some(Order::Desc),
        }
    }
}

#[derive(Deserialize)]
pub struct SubmissionsQuery {
    #[serde(with = "serde_qs::helpers::comma_separated")]
    #[serde(default = "query_default_status")]
    status: Vec<SubmissionStatus>,
    #[serde(default)]
    page: u32,
    #[serde(default)]
    size: u32,
    #[serde(with = "serde_qs::helpers::comma_separated")]
    #[serde(default)]
    #[expect(dead_code)]
    tags: Vec<String>,
    #[serde(default)]
    sort: SubmissionsQuerySort,
    #[serde(default)]
    author_id: Option<UserId>,
}

#[derive(Deserialize)]
pub struct SubmissionsCountQuery {
    #[serde(with = "serde_qs::helpers::comma_separated")]
    #[serde(default = "query_default_status")]
    status: Vec<SubmissionStatus>,
    #[serde(default)]
    size: u32,
    #[serde(with = "serde_qs::helpers::comma_separated")]
    #[serde(default)]
    #[expect(dead_code)]
    tags: Vec<String>,
    #[serde(default)]
    author_id: Option<UserId>,
}

fn query_default_status() -> Vec<SubmissionStatus> {
    vec![SubmissionStatus::Verified]
}

pub async fn query_submissions(
    State(ctx): State<ApiCtx>,
    auth: Option<AuthInfo>,
    query: QsQuery<SubmissionsQuery>,
) -> ApiResult<Json<Vec<SubmissionResponse>>> {
    let subs = ctx
        .db
        .query_submissions_with_tags(
            (query.size != 0).then_some(query.size),
            query.page * query.size,
            query.status.as_slice(),
            query.author_id,
            query.sort.into(),
        )
        .await?;

    let mut response: Vec<_> = subs.into_iter().map(SubmissionResponse::from).collect();

    for sub in response.iter_mut() {
        let Ok(url) = sub.link.parse() else { continue };
        if !is_itch_url(&url) {
            continue;
        }
        match ctx.itch.get_game_data(url).await {
            Err(err) => error!("failed to fetch data about game {}: {err}", sub.link),
            Ok(data) => sub.screenshots_count = data.screenshots.len(),
        }
    }

    if let Some(auth) = auth {
        for sub in response.iter_mut() {
            sub.rate = ctx
                .db
                .get_user_submission_rate(sub.id, auth.user_id)
                .await?;
        }
    }

    Ok(Json(response))
}

pub async fn get_submission(
    State(ctx): State<ApiCtx>,
    auth: Option<AuthInfo>,
    Path(id): Path<i32>,
) -> ApiResult {
    if let Ok(sub) = ctx.db.get_submission_with_tags(id).await {
        let mut response = SubmissionResponse::from(sub);
        if let Ok(url) = Url::parse(&response.link)
            && is_itch_url(&url)
        {
            match ctx.itch.get_game_data(url).await {
                Err(err) => error!("failed to fetch data about game {}: {err}", response.link),
                Ok(data) => response.screenshots_count = data.screenshots.len(),
            }
        }

        if let Some(auth) = auth {
            response.rate = ctx.db.get_user_submission_rate(id, auth.user_id).await?;
        }

        Ok(Json(response).into_response())
    } else {
        Ok(StatusCode::NOT_FOUND.into_response())
    }
}

pub async fn get_submission_screenshot(
    State(ctx): State<ApiCtx>,
    Path((id, index)): Path<(i32, u32)>,
) -> ApiResult {
    let sub = ctx.subs.get_submission(id).await?;
    let data = ctx.itch.get_game_data(sub.link).await?;
    if let Some(screenshoot) = data.screenshots.get(index as usize) {
        utils::proxy(&ctx.client, screenshoot.clone()).await
    } else {
        Ok(StatusCode::NOT_FOUND.into_response())
    }
}

pub async fn get_submissions_count(
    State(ctx): State<ApiCtx>,
    query: QsQuery<SubmissionsCountQuery>,
) -> ApiResult<Json<SubmissionsCountResponse>> {
    let total = ctx
        .db
        .query_submissions_count(query.status.as_slice(), query.author_id)
        .await?;
    Ok(Json(SubmissionsCountResponse {
        total,
        pages: if query.size == 0 {
            1
        } else {
            total.div_ceil(query.size)
        },
    }))
}

#[derive(Serialize)]
pub struct SubmissionsCountResponse {
    pub total: u32,
    pub pages: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubmissionResponse {
    pub id: i32,
    pub status: SubmissionStatus,
    pub name: String,
    pub link: String,
    pub date: NaiveDate,
    pub author: String,
    pub additional_info: Option<String>,
    pub tags: Vec<String>,
    pub user_id: Option<UserId>,
    pub rating: i32,
    pub rate: Option<Rate>,
    pub screenshots_count: usize,
}

impl From<SubmissionWithTags> for SubmissionResponse {
    fn from(value: SubmissionWithTags) -> Self {
        Self {
            id: value.base.id,
            status: value.base.status,
            name: value.base.name,
            link: value.base.link,
            date: value.base.date,
            author: value.base.author,
            additional_info: value.base.additional_info,
            tags: value.tags,
            user_id: value.base.user_id,
            rating: value.base.rating,
            rate: None,
            screenshots_count: 0,
        }
    }
}

const MIN_REPUTATION_FOR_RATING: i32 = 20;

pub async fn rate_submission_up(
    State(ctx): State<ApiCtx>,
    auth: AuthInfo,
    Path(sub_id): Path<i32>,
) -> ApiResult {
    let user = ctx.users.get_user(auth.user_id).await?;
    if user.reputation < MIN_REPUTATION_FOR_RATING {
        return Ok(StatusCode::FORBIDDEN.into_response());
    };

    ctx.subs
        .rate_submission(auth.user_id, sub_id, Some(Rate::Up))
        .await?;
    Ok(StatusCode::OK.into_response())
}

pub async fn rate_submission_down(
    State(ctx): State<ApiCtx>,
    auth: AuthInfo,
    Path(sub_id): Path<i32>,
) -> ApiResult {
    let user = ctx.users.get_user(auth.user_id).await?;
    if user.reputation < MIN_REPUTATION_FOR_RATING {
        return Ok(StatusCode::FORBIDDEN.into_response());
    };

    ctx.subs
        .rate_submission(auth.user_id, sub_id, Some(Rate::Down))
        .await?;
    Ok(StatusCode::OK.into_response())
}

pub async fn unrate_submission(
    State(ctx): State<ApiCtx>,
    auth: AuthInfo,
    Path(sub_id): Path<i32>,
) -> ApiResult {
    let user = ctx.users.get_user(auth.user_id).await?;
    if user.reputation < MIN_REPUTATION_FOR_RATING {
        return Ok(StatusCode::FORBIDDEN.into_response());
    };

    ctx.subs.rate_submission(auth.user_id, sub_id, None).await?;
    Ok(StatusCode::OK.into_response())
}
