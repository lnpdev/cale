//! Server side of the agents. Each agent opens a connection to this server, which then
//! sends requests through it. Machines behind a router need no open port that way.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};

use axum::{
    Json,
    body::Body,
    extract::{Path, Request, State},
    http::{
        HeaderMap, HeaderName, StatusCode,
        header::{AUTHORIZATION, CACHE_CONTROL, CONNECTION, CONTENT_TYPE, UPGRADE},
    },
    middleware::Next,
    response::{IntoResponse, Response},
};
use hyper::{
    client::conn::http2::{Builder, SendRequest},
    upgrade::OnUpgrade,
};
use hyper_util::rt::{TokioExecutor, TokioTimer};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use tokio::task::AbortHandle;

use super::{
    AppState,
    auth::{self, User},
    environments::LOCAL,
    error::ApiError,
    extract::JsonBody,
};

/// Once the connection is accepted, it carries HTTP/2 with the server as the client.
pub const PROTOCOL: &str = "cale-agent";
/// Who sent the request. Agents trust it, it only comes through their own connection.
pub const USER_HEADER: HeaderName = HeaderName::from_static("x-cale-user");
pub const VERSION_HEADER: HeaderName = HeaderName::from_static("x-cale-version");
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Both sides check that the other one still answers, proxies also close idle connections.
pub const PING_INTERVAL: Duration = Duration::from_secs(20);
pub const PING_TIMEOUT: Duration = Duration::from_secs(20);

const MAX_NAME_LENGTH: usize = 64;

/// Agents connected right now, by id.
#[derive(Clone, Default)]
pub struct Agents(Arc<Mutex<HashMap<i64, Connection>>>);

struct Connection {
    requests: SendRequest<Body>,
    version: String,
    /// Stopping this task closes the connection.
    task: AbortHandle,
}

impl Agents {
    fn requests(&self, id: i64) -> Option<SendRequest<Body>> {
        let connections = self.lock();
        let connection = connections.get(&id)?;
        (!connection.requests.is_closed()).then(|| connection.requests.clone())
    }

    /// Returns `None` when the agent is not connected.
    fn version(&self, id: i64) -> Option<String> {
        let connections = self.lock();
        let connection = connections.get(&id)?;
        (!connection.requests.is_closed()).then(|| connection.version.clone())
    }

    /// Returns `false` when this agent already has a working connection.
    fn insert(&self, id: i64, connection: Connection) -> bool {
        let mut connections = self.lock();
        if let Some(current) = connections.get(&id)
            && !current.requests.is_closed()
        {
            return false;
        }
        connections.insert(id, connection);
        true
    }

    /// Leaves the connection alone if a new one took its place.
    fn remove_closed(&self, id: i64) {
        let mut connections = self.lock();
        if let Some(current) = connections.get(&id)
            && current.requests.is_closed()
        {
            connections.remove(&id);
        }
    }

    fn disconnect(&self, id: i64) {
        if let Some(connection) = self.lock().remove(&id) {
            connection.task.abort();
        }
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<i64, Connection>> {
        self.0.lock().expect("agents lock poisoned")
    }
}

#[derive(Serialize)]
pub struct Agent {
    id: i64,
    name: String,
    connected: bool,
    /// Whether it runs another version than this server.
    outdated: bool,
    /// Unix time in seconds.
    last_seen_at: Option<i64>,
}

pub async fn list(State(state): State<AppState>) -> Result<Json<Vec<Agent>>, ApiError> {
    let rows: Vec<(i64, String, Option<i64>)> =
        sqlx::query_as("SELECT id, name, last_seen_at FROM agents ORDER BY name")
            .fetch_all(&state.db)
            .await?;
    let agents = rows
        .into_iter()
        .map(|(id, name, last_seen_at)| {
            let version = state.agents.version(id);
            Agent {
                id,
                name,
                connected: version.is_some(),
                outdated: version.is_some_and(|version| version != VERSION),
                last_seen_at,
            }
        })
        .collect();
    Ok(Json(agents))
}

#[derive(Deserialize)]
pub struct NewAgent {
    name: String,
}

#[derive(Serialize)]
pub struct CreatedAgent {
    id: i64,
    /// Only given once, the server does not keep it.
    token: String,
}

pub async fn create(
    State(state): State<AppState>,
    JsonBody(body): JsonBody<NewAgent>,
) -> Result<(StatusCode, Json<CreatedAgent>), ApiError> {
    let name = body.name.trim();
    if name.is_empty()
        || name.chars().count() > MAX_NAME_LENGTH
        || name.chars().any(char::is_control)
    {
        return Err(ApiError::BadRequest(format!(
            "The name must have 1 to {MAX_NAME_LENGTH} characters"
        )));
    }

    let token = auth::random_hex::<32>()?;
    let id: Option<i64> = sqlx::query_scalar(
        "INSERT INTO agents (name, token_hash) VALUES (?, ?)
         ON CONFLICT (name) DO NOTHING
         RETURNING id",
    )
    .bind(name)
    .bind(auth::hash_token(&token))
    .fetch_optional(&state.db)
    .await?;
    let id = id.ok_or_else(|| {
        ApiError::BadRequest("Another machine already has this name".to_owned())
    })?;
    Ok((StatusCode::CREATED, Json(CreatedAgent { id, token })))
}

/// Its token stops working. Nothing changes on the machine itself.
pub async fn remove(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    let deleted = sqlx::query("DELETE FROM agents WHERE id = ?")
        .bind(id)
        .execute(&state.db)
        .await?;
    state.agents.disconnect(id);
    if deleted.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Called by the agents, with their token.
pub async fn connect(
    State(state): State<AppState>,
    headers: HeaderMap,
    mut request: Request,
) -> Result<Response, ApiError> {
    let header = |name: HeaderName| headers.get(name)?.to_str().ok();
    let token = header(AUTHORIZATION)
        .and_then(|value| value.strip_prefix("Bearer "))
        .ok_or(ApiError::Unauthorized)?;
    let agent: Option<(i64, String)> =
        sqlx::query_as("SELECT id, name FROM agents WHERE token_hash = ?")
            .bind(auth::hash_token(token))
            .fetch_optional(&state.db)
            .await?;
    let (id, name) = agent.ok_or(ApiError::Unauthorized)?;

    if header(UPGRADE) != Some(PROTOCOL) {
        return Err(ApiError::BadRequest(
            "The Upgrade header is missing, check that the reverse proxy forwards it".to_owned(),
        ));
    }
    if state.agents.requests(id).is_some() {
        return Err(ApiError::AgentConnected);
    }

    let version = header(VERSION_HEADER).unwrap_or_default().to_owned();
    let upgrade = hyper::upgrade::on(&mut request);
    tokio::spawn(async move {
        if let Err(error) = serve(&state, id, &name, version, upgrade).await {
            tracing::warn!("connection of agent {name} failed: {error:#}");
        }
    });
    let headers = [(CONNECTION, "upgrade"), (UPGRADE, PROTOCOL)];
    Ok((StatusCode::SWITCHING_PROTOCOLS, headers).into_response())
}

/// Keeps the connection of an agent until it closes.
async fn serve(
    state: &AppState,
    id: i64,
    name: &str,
    version: String,
    upgrade: OnUpgrade,
) -> anyhow::Result<()> {
    let (requests, connection): (SendRequest<Body>, _) = Builder::new(TokioExecutor::new())
        .timer(TokioTimer::new())
        .keep_alive_interval(PING_INTERVAL)
        .keep_alive_timeout(PING_TIMEOUT)
        .keep_alive_while_idle(true)
        .handshake(upgrade.await?)
        .await?;

    let mut stopping = state.stopping.clone();
    let task = tokio::spawn(async move {
        // Logs of other machines would otherwise keep the server from stopping.
        let stopped = async {
            let _ = stopping.wait_for(|stopping| *stopping).await;
        };
        tokio::select! {
            result = connection => if let Err(error) = result {
                tracing::debug!("agent connection closed: {error}");
            },
            () = stopped => {}
        }
    });
    let connection = Connection {
        requests,
        version,
        task: task.abort_handle(),
    };
    if !state.agents.insert(id, connection) {
        task.abort();
        return Ok(());
    }
    // The machine may have been removed while it was connecting.
    if !mark_seen(&state.db, id).await? {
        state.agents.disconnect(id);
        return Ok(());
    }

    tracing::info!("agent {name} connected");
    // It ends with an error when the machine is removed, which is fine.
    let _ = task.await;
    state.agents.remove_closed(id);
    tracing::info!("agent {name} disconnected");
    mark_seen(&state.db, id).await?;
    Ok(())
}

/// Returns `false` when the agent does not exist anymore.
async fn mark_seen(db: &SqlitePool, id: i64) -> sqlx::Result<bool> {
    let updated = sqlx::query("UPDATE agents SET last_seen_at = unixepoch() WHERE id = ?")
        .bind(id)
        .execute(db)
        .await?;
    Ok(updated.rows_affected() > 0)
}

/// Sends the requests about another machine to its agent, which has the same routes.
/// Has to run after `require_session`.
pub async fn forward(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Result<Response, ApiError> {
    let target = request
        .uri()
        .path()
        .strip_prefix("/environments/")
        .and_then(|path| path.split_once('/'));
    let Some((environment, path)) = target.filter(|(environment, _)| *environment != LOCAL) else {
        return Ok(next.run(request).await);
    };

    let id: i64 = environment.parse().map_err(|_| ApiError::NotFound)?;
    let user = request
        .extensions()
        .get::<User>()
        .ok_or(ApiError::Unauthorized)?;
    let mut requests = state.agents.requests(id).ok_or(ApiError::AgentOffline)?;

    let query = request.uri().query();
    let query = query.map(|query| format!("?{query}")).unwrap_or_default();
    // Only what the agent needs: the session cookie must not leave this server.
    let mut forwarded = axum::http::Request::builder()
        .method(request.method())
        .uri(format!("http://agent/environments/{LOCAL}/{path}{query}"))
        .header(USER_HEADER, &user.username);
    if let Some(content_type) = request.headers().get(CONTENT_TYPE) {
        forwarded = forwarded.header(CONTENT_TYPE, content_type);
    }
    let forwarded = forwarded.body(request.into_body())?;

    let answer = requests.send_request(forwarded).await.map_err(|error| {
        tracing::warn!("request to agent {id} failed: {error}");
        ApiError::AgentOffline
    })?;

    // Browsers must not run what another machine sends as a page of this server.
    let mut response = Response::builder()
        .status(answer.status())
        .header("x-content-type-options", "nosniff");
    if let Some(content_type) = answer.headers().get(CONTENT_TYPE)
        && [b"application/json".as_slice(), b"text/plain"]
            .iter()
            .any(|allowed| content_type.as_bytes().starts_with(allowed))
    {
        response = response.header(CONTENT_TYPE, content_type);
    }
    for name in [CACHE_CONTROL, HeaderName::from_static("x-accel-buffering")] {
        if let Some(value) = answer.headers().get(&name) {
            response = response.header(name, value);
        }
    }
    Ok(response.body(Body::new(answer.into_body()))?)
}
