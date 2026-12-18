use crate::{
    api::{ApiCtx, ApiResult},
    db::{Order, SubmissionStatus, SubmissionWithTags},
};
use axum::{Json, extract::State};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use serde_qs::axum::QsQuery;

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
}

fn query_default_status() -> Vec<SubmissionStatus> {
    vec![SubmissionStatus::Verified]
}

pub async fn query_submissions(
    State(ctx): State<ApiCtx>,
    query: QsQuery<SubmissionsQuery>,
) -> ApiResult<Json<Vec<SubmissionResponse>>> {
    let subs = ctx
        .db
        .query_submissions_with_tags(
            (query.size != 0).then_some(query.size),
            query.page * query.size,
            query.status.as_slice(),
            query.sort.into(),
        )
        .await?;

    let response = subs.into_iter().map(SubmissionResponse::from).collect();
    Ok(Json(response))
}

pub async fn get_submissions_count(
    State(ctx): State<ApiCtx>,
    query: QsQuery<SubmissionsCountQuery>,
) -> ApiResult<Json<SubmissionsCountResponse>> {
    let total = ctx
        .db
        .query_submissions_count(query.status.as_slice())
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
        }
    }
}
