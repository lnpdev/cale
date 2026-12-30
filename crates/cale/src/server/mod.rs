mod api;
mod error;
mod web;

use std::net::SocketAddr;

use anyhow::Context;
use axum::{Router, routing::get};
use tokio::{
    net::TcpListener,
    signal::unix::{SignalKind, signal},
};
use tower_http::trace::TraceLayer;

pub async fn run(listen: SocketAddr) -> anyhow::Result<()> {
    let mut sigint = signal(SignalKind::interrupt())?;
    let mut sigterm = signal(SignalKind::terminate())?;

    let listener = TcpListener::bind(listen)
        .await
        .with_context(|| format!("failed to listen on {listen}"))?;
    tracing::info!("listening on http://{}", listener.local_addr()?);

    axum::serve(listener, router())
        .with_graceful_shutdown(async move {
            tokio::select! {
                _ = sigint.recv() => {}
                _ = sigterm.recv() => {}
            }
            tracing::info!("shutting down");
        })
        .await?;

    Ok(())
}

fn router() -> Router {
    Router::new()
        .nest("/api", api::router())
        .fallback(get(web::serve))
        .layer(TraceLayer::new_for_http())
}
