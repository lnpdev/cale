mod api;
mod auth;
mod cipher;
mod db;
mod environments;
mod error;
mod extract;
mod history;
mod stacks;
mod web;

use std::{
    net::SocketAddr,
    path::{self, Path},
    sync::Arc,
};

use anyhow::Context;
use axum::{Router, routing::get};
use sqlx::SqlitePool;
use tokio::{
    net::TcpListener,
    signal::unix::{SignalKind, signal},
    sync::watch,
};
use tower_http::trace::TraceLayer;

use crate::{deployments::Deployments, docker::RequestedStops};
use auth::Auth;
use cipher::Cipher;

#[derive(Clone)]
struct AppState {
    db: SqlitePool,
    cipher: Arc<Cipher>,
    auth: Arc<Auth>,
    deployments: Deployments,
    stops: RequestedStops,
    /// Absolute path of the folder where new stacks are created.
    stacks_dir: Arc<Path>,
    /// Becomes true on shutdown. Endless responses have to watch it, the server waits
    /// for every response to finish before it stops.
    stopping: watch::Receiver<bool>,
}

pub async fn run(listen: SocketAddr, data_dir: &Path, stacks_dir: &Path) -> anyhow::Result<()> {
    let mut sigint = signal(SignalKind::interrupt())?;
    let mut sigterm = signal(SignalKind::terminate())?;

    let db = db::open(data_dir).await?;
    history::mark_interrupted(&db).await?;
    let cipher = Arc::new(Cipher::open(data_dir)?);
    let auth = Arc::new(Auth::new().await?);
    let (stop, stopping) = watch::channel(false);
    let app = router(AppState {
        db: db.clone(),
        cipher,
        auth,
        deployments: Deployments::default(),
        stops: RequestedStops::default(),
        stacks_dir: path::absolute(stacks_dir)?.into(),
        stopping,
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
        stop.send_replace(true);
    })
    .await?;

    db.close().await;
    Ok(())
}

/// Works while the server is running. Returns the new password.
pub async fn reset_password(data_dir: &Path, username: &str) -> anyhow::Result<String> {
    // Opening the database would create an empty one.
    anyhow::ensure!(
        data_dir.join("cale.db").exists(),
        "no database in {}, check --data-dir",
        data_dir.display()
    );
    let db = db::open(data_dir).await?;
    let password = auth::reset_password(&db, username).await?;
    db.close().await;
    Ok(password)
}

fn router(state: AppState) -> Router {
    Router::new()
        .nest("/api", api::router(state))
        .fallback(get(web::serve))
        .layer(TraceLayer::new_for_http())
}
