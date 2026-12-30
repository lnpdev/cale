use axum::{
    Json, Router, middleware,
    routing::{get, post},
};
use serde::Serialize;

use super::{AppState, auth, environments, error::ApiError};

pub fn router(state: AppState) -> Router {
    // New routes go here, unless they really have to work without a session.
    let protected = Router::new()
        .route("/auth/me", get(auth::me))
        .route("/auth/logout", post(auth::logout))
        .route(
            "/environments/{environment}/stacks",
            get(environments::stacks),
        )
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            auth::require_session,
        ));

    let public = Router::new()
        .route("/health", get(health))
        .route("/setup", get(auth::setup_status))
        .route("/auth/register", post(auth::register))
        .route("/auth/register/code", post(auth::print_setup_code))
        .route("/auth/login", post(auth::login));

    public
        .merge(protected)
        .fallback(|| async { ApiError::NotFound })
        .method_not_allowed_fallback(|| async { ApiError::MethodNotAllowed })
        .with_state(state)
}

#[derive(Serialize)]
struct Health {
    status: &'static str,
    version: &'static str,
}

async fn health() -> Json<Health> {
    Json(Health {
        status: "ok",
        version: env!("CARGO_PKG_VERSION"),
    })
}
