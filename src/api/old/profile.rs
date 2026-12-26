use crate::{
    api::{ApiCtx, ApiResult},
    service::users::Notification,
};
use axum::{
    Json,
    extract::{Query, State},
    response::IntoResponse,
};
use serde::{Deserialize, Serialize};
use crate::api::v2::auth::AuthInfo;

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
    auth: AuthInfo,
    Query(query): Query<NotificationsQuery>,
) -> ApiResult {

    let data = match query.filter {
        NotificationFiler::New => ctx.db.get_no_seen_notifications(auth.user_id).await?,
        NotificationFiler::All => ctx.db.get_all_notifications(auth.user_id).await?,
    };

    ctx.db.mark_all_notifications_seen(auth.user_id).await?;

    let model: Vec<_> = data.into_iter().map(NotificationResponse::from).collect();
    Ok(Json(model).into_response())
}
