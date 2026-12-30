mod api;
mod auth;
mod db;
mod environments;
mod error;
mod extract;
mod web;

use std::{net::SocketAddr, path::Path, sync::Arc};

use anyhow::Context;
use axum::{Router, routing::get};
use sqlx::SqlitePool;
use tokio::{
    net::TcpListener,
    signal::unix::{SignalKind, signal},
};
use tower_http::trace::TraceLayer;

use crate::{deployments::Deployments, docker::RequestedStops};
use auth::Auth;

#[derive(Clone)]
struct AppState {
    db: SqlitePool,
    auth: Arc<Auth>,
    deployments: Deployments,
    stops: RequestedStops,
}

pub async fn run(listen: SocketAddr, data_dir: &Path) -> anyhow::Result<()> {
    let mut sigint = signal(SignalKind::interrupt())?;
    let mut sigterm = signal(SignalKind::terminate())?;

    let db = db::open(data_dir).await?;
    let auth = Arc::new(Auth::new().await?);
    let app = router(AppState {
        db: db.clone(),
        auth,
        deployments: Deployments::default(),
        stops: RequestedStops::default(),
    });

    let listener = TcpListener::bind(listen)
        .await
        .with_context(|| format!("failed to listen on {listen}"))?;
    tracing::info!("listening on http://{}", listener.local_addr()?);

    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(async move {
        tokio::select! {
            _ = sigint.recv() => {}
            _ = sigterm.recv() => {}
        }
        tracing::info!("shutting down");
    })
    .await?;

    db.close().await;
    Ok(())
}

fn router(state: AppState) -> Router {
    Router::new()
        .nest("/api", api::router(state))
        .fallback(get(web::serve))
        .layer(TraceLayer::new_for_http())
}
