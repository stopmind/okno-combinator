use crate::{
    api::{ApiCtx, ApiResult},
    service::users::Notification,
};
use axum::{
    Json,
    extract::{Path, Query, State},
    response::IntoResponse,
};
use serde::{Deserialize, Serialize};

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
enum NotificationFiler {
    #[default]
    All,
    New,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct NotificationsQuery {
    filter: NotificationFiler,
}

#[derive(Serialize)]
pub struct NotificationResponse {
    id: i32,
    title: String,
    body: String,
}

impl From<Notification> for NotificationResponse {
    fn from(value: Notification) -> Self {
        NotificationResponse {
            id: value.id,
            title: value.title,
            body: value.body,
        }
    }
}

pub async fn get_user_notifications(
    State(ctx): State<ApiCtx>,
    Path(token): Path<String>,
    Query(query): Query<NotificationsQuery>,
) -> ApiResult {
    let user = ctx.users.auth_user(&token)?;

    let data = match query.filter {
        NotificationFiler::New => ctx.db.get_no_seen_notifications(user).await?,
        NotificationFiler::All => ctx.db.get_all_notifications(user).await?,
    };

    ctx.db.mark_all_notifications_seen(user).await?;

    let model: Vec<_> = data.into_iter().map(NotificationResponse::from).collect();
    Ok(Json(model).into_response())
}
