mod agent;
mod agents;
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
use agents::Agents;
use auth::Auth;
use cipher::Cipher;

#[derive(Clone)]
struct AppState {
    db: SqlitePool,
    cipher: Arc<Cipher>,
    auth: Arc<Auth>,
    /// Always empty on an agent.
    agents: Agents,
    deployments: Deployments,
    stops: RequestedStops,
    /// Absolute path of the folder with the database.
    data_dir: Arc<Path>,
    /// Absolute path of the folder where new stacks are created.
    stacks_dir: Arc<Path>,
    /// Becomes true on shutdown. Endless responses have to watch it, the server waits
    /// for every response to finish before it stops.
    stopping: watch::Receiver<bool>,
}

/// Also returns what makes `stopping` true.
async fn open_state(
    data_dir: &Path,
    stacks_dir: &Path,
) -> anyhow::Result<(AppState, watch::Sender<bool>)> {
    let db = db::open(data_dir).await?;
    history::mark_interrupted(&db).await?;
    let (stop, stopping) = watch::channel(false);
    let state = AppState {
        db,
        cipher: Arc::new(Cipher::open(data_dir)?),
        auth: Arc::new(Auth::new().await?),
        agents: Agents::default(),
        deployments: Deployments::default(),
        stops: RequestedStops::default(),
        data_dir: path::absolute(data_dir)?.into(),
        stacks_dir: path::absolute(stacks_dir)?.into(),
        stopping,
    };
    Ok((state, stop))
}

/// Listens to the signals right away, then resolves when one asks to stop.
fn shutdown_signal() -> anyhow::Result<impl Future<Output = ()> + Send + 'static> {
    let mut sigint = signal(SignalKind::interrupt())?;
    let mut sigterm = signal(SignalKind::terminate())?;
    Ok(async move {
        tokio::select! {
            _ = sigint.recv() => {}
            _ = sigterm.recv() => {}
        }
        tracing::info!("shutting down");
    })
}

pub async fn run(listen: SocketAddr, data_dir: &Path, stacks_dir: &Path) -> anyhow::Result<()> {
    let shutdown = shutdown_signal()?;
    let (state, stop) = open_state(data_dir, stacks_dir).await?;
    let db = state.db.clone();
    let app = router(state);

    let listener = TcpListener::bind(listen)
        .await
        .with_context(|| format!("failed to listen on {listen}"))?;
    tracing::info!("listening on http://{}", listener.local_addr()?);

    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(async move {
        shutdown.await;
        stop.send_replace(true);
    })
    .await?;

    db.close().await;
    Ok(())
}

/// Lets the Cale server at this address manage this machine.
pub async fn run_agent(
    server: &str,
    token: &str,
    data_dir: &Path,
    stacks_dir: &Path,
) -> anyhow::Result<()> {
    let shutdown = shutdown_signal()?;
    // Dropping the sender would count as a shutdown for the logs.
    let (state, _stop) = open_state(data_dir, stacks_dir).await?;
    let db = state.db.clone();
    tokio::select! {
        result = agent::run(api::agent_router(state), server, token) => result?,
        () = shutdown => {}
    }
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
