use crate::api::{
    ApiCtx,
    v2::{
        profile::auth,
        submit::{get_submissions_count, query_submissions},
    },
};
use axum::{
    Router, middleware,
    routing::{get, post},
};

mod profile;
mod submit;

pub fn scheme(ctx: ApiCtx) -> Router<ApiCtx> {
    Router::new()
        .route("/login", post(profile::login))
        .route("/user/{id}", get(profile::get_user_profile))
        .merge(
            Router::new()
                .route(
                    "/me",
                    get(profile::get_my_profile).post(profile::update_my_profile),
                )
                .layer(middleware::from_fn_with_state(ctx, auth)),
        )
        .route("/submissions", get(query_submissions))
        .route("/submissions/count", get(get_submissions_count))
}
