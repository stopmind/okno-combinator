use crate::api::ApiCtx;
use axum::{
    Router, middleware,
    routing::{delete, get, post, put},
};

pub mod auth;
mod profile;
mod submit;

pub fn scheme(ctx: ApiCtx) -> Router<ApiCtx> {
    Router::new()
        .route("/login", post(profile::login))
        .route("/user/{id}", get(profile::get_user_profile))
        .route("/user/{id}/card", get(profile::get_user_card))
        .route("/user/{id}/avatar", get(profile::get_user_avatar))
        .route(
            "/me",
            get(profile::get_my_profile).post(profile::update_my_profile),
        )
        .route(
            "/me/avatar",
            get(profile::get_my_avatar)
                .post(profile::set_my_avatar)
                .delete(profile::delete_my_avatar),
        )
        .route("/me/card", get(profile::get_my_card))
        .route("/submissions", get(submit::query_submissions))
        .route("/submissions/{id}", get(submit::get_submission))
        .route(
            "/submissions/{id}/screenshoots/{idx}",
            get(submit::get_submission_screenshot),
        )
        .route("/submissions/{id}/rate/up", put(submit::rate_submission_up))
        .route(
            "/submissions/{id}/rate/down",
            put(submit::rate_submission_down),
        )
        .route("/submissions/{id}/rate", delete(submit::unrate_submission))
        .route("/submissions/count", get(submit::get_submissions_count))
        .layer(middleware::from_fn_with_state(ctx, auth::auth))
}
