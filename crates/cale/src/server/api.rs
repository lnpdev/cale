use axum::{
    Json, Router, middleware,
    routing::{delete, get, post},
};
use serde::Serialize;

use super::{AppState, agents, auth, environments, error::ApiError};

/// Everything about a Docker host, served by the server and by the agents.
fn environment_routes() -> Router<AppState> {
    Router::new()
        .route(
            "/environments/{environment}/stacks",
            get(environments::stacks).post(environments::create_stack),
        )
        .route(
            "/environments/{environment}/stacks/{stack}",
            delete(environments::forget_stack),
        )
        .route(
            "/environments/{environment}/stacks/{stack}/compose",
            get(environments::compose_files).put(environments::save_compose_file),
        )
        .route(
            "/environments/{environment}/stacks/{stack}/env",
            get(environments::env_file).put(environments::save_env_file),
        )
        .route(
            "/environments/{environment}/stacks/{stack}/generated",
            get(environments::generated_files).post(environments::save_generated_files),
        )
        .route(
            "/environments/{environment}/stacks/{stack}/deployment",
            get(environments::deployment).post(environments::control_stack),
        )
        .route(
            "/environments/{environment}/stacks/{stack}/unused-volumes",
            get(environments::unused_volumes),
        )
        .route(
            "/environments/{environment}/stacks/{stack}/unused-volumes/{volume}",
            delete(environments::remove_volume),
        )
        .route(
            "/environments/{environment}/stacks/{stack}/history",
            get(environments::history),
        )
        .route(
            "/environments/{environment}/stacks/{stack}/history/{id}",
            get(environments::history_entry),
        )
        .route(
            "/environments/{environment}/stacks/{stack}/history/{id}/rollback",
            post(environments::rollback),
        )
        .route(
            "/environments/{environment}/containers/{container}/logs",
            get(environments::container_logs),
        )
        .route(
            "/environments/{environment}/containers/{container}/{action}",
            post(environments::control_container),
        )
}

/// Only reachable through the connection an agent opened to its server.
pub fn agent_router(state: AppState) -> Router {
    environment_routes()
        .route_layer(middleware::from_fn(auth::trust_server))
        .fallback(|| async { ApiError::NotFound })
        .method_not_allowed_fallback(|| async { ApiError::MethodNotAllowed })
        .with_state(state)
}

pub fn router(state: AppState) -> Router {
    // New routes go here, unless they really have to work without a session.
    let protected = Router::new()
        .route("/auth/me", get(auth::me))
        .route("/auth/logout", post(auth::logout))
        .route("/auth/password", post(auth::change_password))
        .route("/agents", get(agents::list).post(agents::create))
        .route("/agents/{id}", delete(agents::remove))
        .merge(
            environment_routes().route_layer(middleware::from_fn_with_state(
                state.clone(),
                agents::forward,
            )),
        )
        // Added last, so it runs first.
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            auth::require_session,
        ));

    let public = Router::new()
        .route("/health", get(health))
        .route("/setup", get(auth::setup_status))
        .route("/auth/register", post(auth::register))
        .route("/auth/register/code", post(auth::print_setup_code))
        .route("/auth/login", post(auth::login))
        // Agents have a token instead of a session.
        .route("/agents/connect", get(agents::connect));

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
