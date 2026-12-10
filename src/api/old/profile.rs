use crate::api::{ApiCtx, ApiResult, old::utils};
use axum::extract::{Path, Request, State};
use serde::{Deserialize, Serialize};

pub async fn get_user_notifications(
    State(ctx): State<ApiCtx>,
    Path(token): Path<String>,
    request: Request,
) -> ApiResult {
    let user = ctx.oknoid.auth_user(&token).await?;
    let id = user.id;

    let query = request.uri().query().unwrap_or_default();
    let url = ctx
        .config
        .oknoid_base
        .join(&format!("/v1/user/{id}/notifications?{query}"))?;

    utils::proxy(&ctx.client, url).await
}
