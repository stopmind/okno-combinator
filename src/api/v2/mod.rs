use crate::{
    api::{
        ApiCtx,
        v2::submit::{get_submissions_count, query_submissions},
    },
    db::{SubmissionStatus, SubmissionWithTags},
};
use axum::{Router, routing::get};
use chrono::NaiveDate;
use serde::Serialize;

mod submit;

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

pub fn scheme() -> Router<ApiCtx> {
    Router::new()
        .route("/submissions", get(query_submissions))
        .route("/submissions/count", get(get_submissions_count))
}
