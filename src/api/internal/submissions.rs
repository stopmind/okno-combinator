use crate::api::{ApiCtx, ApiResult};
use axum::{Json, extract::State, response::IntoResponse};

pub async fn random(State(ctx): State<ApiCtx>) -> ApiResult {
    let sub = ctx.subs.random_submission().await?;
    Ok(Json(sub).into_response())
}
