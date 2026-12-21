mod events;
mod submissions;
mod users;

use crate::api::ApiCtx;
use axum::{
    Router,
    routing::{delete, get, post},
};

pub fn scheme() -> Router<ApiCtx> {
    Router::new()
        .route("/users", post(users::new_user))
        .route(
            "/users/{id}",
            delete(users::delete_user).get(users::get_user),
        )
        .route("/users/{id}/update_names", post(users::update_user_names))
        .route("/users/{id}/bio", post(users::update_user_bio))
        .route("/users/{id}/banned", post(users::set_user_banned))
        .route("/users/{id}/add_rep", post(users::add_user_rep))
        .route("/users/{id}/give_role", post(users::give_user_role))
        .route("/users/{id}/take_role", post(users::take_user_role))
        .route(
            "/users/{id}/token",
            get(users::get_user_token).delete(users::revoke_user_token),
        )
        .route(
            "/users/{id}/notifications",
            post(users::create_user_notification),
        )
        .route(
            "/users/{id}/respect",
            post(users::respect_user),
        )
        .route(
            "/users/{id}/disrespect",
            post(users::disrespect_user),
        )
        .route(
            "/users/{id}/add_respect_usage",
            post(users::add_respect_usage),
        )
        .route(
            "/users/{id}/add_disrespect_usage",
            post(users::add_disrespect_usage),
        )
        .route(
            "/users/by_username/{username}",
            get(users::resolve_username),
        )
        .route(
            "/users/by_first_name/{first_name}",
            get(users::resolve_first_name),
        )
        .route("/users/with_role/{role}", get(users::get_users_with_role))
        .route("/users/count", get(users::get_users_count))
        .route("/top", get(users::get_users_top))
        .route("/submissions/random", get(submissions::random))
        .route("/events_ws", get(events::websocket))
}
