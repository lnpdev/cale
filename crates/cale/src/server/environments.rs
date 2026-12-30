use std::{io, path::PathBuf};

use axum::{
    Extension, Json,
    body::Body,
    extract::{Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
};
use bollard::container::LogOutput;
use futures_util::{StreamExt, TryStreamExt};
use serde::Deserialize;

use super::{AppState, auth::User, error::ApiError, extract::JsonBody, history, stacks};
use crate::{
    deployments::{self, Action, Deployment, Operation, Status},
    docker::{self, ContainerAction, Listing, Stack, Volume},
    generate::{self, Generated},
    locate,
    stack_files::{EnvFile, FileError, StackFiles, TextFile},
};

/// The Docker host this process runs on. Requests about other machines never get here,
/// `agents::forward` sends them to their agent.
pub const LOCAL: &str = "local";

/// Lists the stacks that have containers, and the ones Cale remembers.
pub async fn stacks(
    State(state): State<AppState>,
    Path(environment): Path<String>,
) -> Result<Json<Listing>, ApiError> {
    require_local(&environment)?;
    let mut listing = docker::list_stacks(&state.stops)
        .await
        .map_err(ApiError::Docker)?;

    let mut remembered = stacks::all(&state.db).await?;
    for stack in &listing.stacks {
        let known = remembered.remove(&stack.name);
        if let Some(files) = &stack.files
            && !known.is_some_and(|known| known.files == *files || known.is_replacing(files))
        {
            stacks::remember(&state.db, &stack.name, files).await?;
        }
    }

    let removed = remembered.into_keys().map(Stack::without_containers);
    listing.stacks.extend(removed);
    listing.stacks.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(Json(listing))
}

#[derive(Deserialize)]
pub struct NewStack {
    name: String,
    compose: String,
    env: Option<String>,
}

/// Only writes the files, the stack still has to be deployed.
pub async fn create_stack(
    State(state): State<AppState>,
    Path(environment): Path<String>,
    JsonBody(body): JsonBody<NewStack>,
) -> Result<StatusCode, ApiError> {
    require_local(&environment)?;
    if !is_valid_name(&body.name) {
        return Err(ApiError::BadRequest(
            "Use only lowercase letters, digits, dashes and underscores, and start with a letter or a digit"
                .to_owned(),
        ));
    }
    match find_files(&state, &environment, &body.name).await {
        Ok(_) => return Err(ApiError::StackExists),
        Err(ApiError::NotFound) => {}
        Err(error) => return Err(error),
    }

    let env = body.env.filter(|env| !env.trim().is_empty());
    let files = StackFiles::create(&state.stacks_dir, &body.name, body.compose, env)
        .await
        .map_err(|error| match error {
            FileError::Access { error, .. } if error.kind() == io::ErrorKind::AlreadyExists => {
                ApiError::StackExists
            }
            error => ApiError::File(error),
        })?;
    stacks::remember(&state.db, &body.name, &files).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Same rule as Compose for project names. It also keeps the folder inside the stacks one.
fn is_valid_name(name: &str) -> bool {
    let is_alphanumeric = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit();
    name.len() <= 64
        && name.starts_with(is_alphanumeric)
        && name
            .chars()
            .all(|c| is_alphanumeric(c) || c == '-' || c == '_')
}

/// Drops a removed stack from the list with its history, its files stay where they are.
pub async fn forget_stack(
    State(state): State<AppState>,
    Path((environment, stack)): Path<(String, String)>,
) -> Result<StatusCode, ApiError> {
    require_local(&environment)?;
    let files = docker::find_stack_files(&stack)
        .await
        .map_err(ApiError::Docker)?;
    if files.is_some() {
        return Err(ApiError::BadRequest(
            "This stack still has containers, remove it first".to_owned(),
        ));
    }
    stacks::forget(&state.db, &stack).await?;
    history::delete(&state.db, &stack).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn control_container(
    State(state): State<AppState>,
    Path((environment, container, action)): Path<(String, String, ContainerAction)>,
) -> Result<StatusCode, ApiError> {
    require_local(&environment)?;
    let id = docker::container_id(&container)
        .await
        .map_err(ApiError::Docker)?;
    if docker::is_own_container(&id) {
        return Err(ApiError::OwnContainer);
    }

    docker::control_container(&id, action)
        .await
        .map_err(ApiError::Docker)?;
    if action == ContainerAction::Stop {
        state.stops.record(&[id]).await;
    }
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct LogsQuery {
    /// Unix time in seconds, 0 for no limit.
    #[serde(default)]
    since: i32,
}

/// Plain text that goes on until the container stops or the client leaves.
pub async fn container_logs(
    State(state): State<AppState>,
    Path((environment, container)): Path<(String, String)>,
    Query(query): Query<LogsQuery>,
) -> Result<impl IntoResponse, ApiError> {
    require_local(&environment)?;
    // Reports a missing container as an error, before the response starts.
    let id = docker::container_id(&container)
        .await
        .map_err(ApiError::Docker)?;

    let mut stopping = state.stopping;
    let logs = docker::container_logs(&id, query.since)
        .map_err(ApiError::Docker)?
        .map_ok(LogOutput::into_bytes)
        .take_until(async move {
            let _ = stopping.wait_for(|stopping| *stopping).await;
        });
    let headers = [
        ("content-type", "text/plain; charset=utf-8"),
        ("cache-control", "no-store"),
        // Nginx would otherwise hold the lines back.
        ("x-accel-buffering", "no"),
    ];
    Ok((headers, Body::from_stream(logs)))
}

pub async fn compose_files(
    State(state): State<AppState>,
    Path((environment, stack)): Path<(String, String)>,
) -> Result<Json<Vec<TextFile>>, ApiError> {
    let files = reach_files(&state, &environment, &stack).await?;
    let compose = files.read_compose().await.map_err(ApiError::File)?;
    Ok(Json(compose))
}

#[derive(Deserialize)]
pub struct ComposeBody {
    /// Which file to save, a stack can have several.
    path: PathBuf,
    content: String,
    /// Content the edit started from, so a change made elsewhere is never overwritten.
    previous: String,
}

pub async fn save_compose_file(
    State(state): State<AppState>,
    Path((environment, stack)): Path<(String, String)>,
    JsonBody(body): JsonBody<ComposeBody>,
) -> Result<StatusCode, ApiError> {
    let files = reach_files(&state, &environment, &stack).await?;
    files
        .write_compose(body.path, body.content, body.previous)
        .await
        .map_err(ApiError::File)?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn env_file(
    State(state): State<AppState>,
    Path((environment, stack)): Path<(String, String)>,
) -> Result<Json<EnvFile>, ApiError> {
    let files = reach_files(&state, &environment, &stack).await?;
    let env = files.read_env().await.map_err(ApiError::File)?;
    Ok(Json(env))
}

#[derive(Deserialize)]
pub struct EnvBody {
    content: String,
    /// Same as for compose files, missing when there was no .env file.
    previous: Option<String>,
}

pub async fn save_env_file(
    State(state): State<AppState>,
    Path((environment, stack)): Path<(String, String)>,
    JsonBody(body): JsonBody<EnvBody>,
) -> Result<StatusCode, ApiError> {
    let files = reach_files(&state, &environment, &stack).await?;
    files
        .write_env(body.content, body.previous)
        .await
        .map_err(ApiError::File)?;
    Ok(StatusCode::NO_CONTENT)
}

/// Files made from the containers of a stack, only to show them.
pub async fn generated_files(
    State(state): State<AppState>,
    Path((environment, stack)): Path<(String, String)>,
) -> Result<Json<Generated>, ApiError> {
    check_generation(&state, &environment, &stack).await?;
    let details = docker::stack_details(&stack)
        .await
        .map_err(ApiError::Docker)?;
    if details.services.is_empty() {
        return Err(ApiError::BadRequest(
            "This stack has no containers to generate the files from".to_owned(),
        ));
    }
    Ok(Json(generate::generate(&stack, &details)))
}

#[derive(Deserialize)]
pub struct GeneratedBody {
    compose: String,
    env: String,
}

/// Writes the files in a new folder and uses them from now on. The containers and the
/// original files stay as they are.
pub async fn save_generated_files(
    State(state): State<AppState>,
    Path((environment, stack)): Path<(String, String)>,
    JsonBody(body): JsonBody<GeneratedBody>,
) -> Result<StatusCode, ApiError> {
    check_generation(&state, &environment, &stack).await?;
    let latest = state.deployments.latest(&stack);
    if latest.is_some_and(|deployment| deployment.status == Status::Running) {
        return Err(ApiError::AlreadyDeploying);
    }
    // The name becomes a folder, and it comes from the client.
    if !is_valid_name(&stack) {
        return Err(ApiError::BadRequest(
            "Cale cannot create a folder with the name of this stack".to_owned(),
        ));
    }
    let replaced = docker::find_stack_files(&stack)
        .await
        .map_err(ApiError::Docker)?;

    let env = Some(body.env).filter(|env| !env.trim().is_empty());
    let created = StackFiles::create(
        &state.stacks_dir,
        &stack,
        body.compose.clone(),
        env.clone(),
    )
    .await;
    let files = match created {
        // What is left of the original stack may be there, it must not be overwritten.
        Err(FileError::Access { error, .. }) if error.kind() == io::ErrorKind::AlreadyExists => {
            let folder = format!("{stack}-generated");
            StackFiles::create(&state.stacks_dir, &folder, body.compose, env).await
        }
        created => created,
    }
    .map_err(ApiError::File)?;
    stacks::replace(&state.db, &stack, &files, replaced.as_ref()).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The original files are always better, so they are only replaced when out of reach.
async fn check_generation(
    state: &AppState,
    environment: &str,
    stack: &str,
) -> Result<(), ApiError> {
    require_local(environment)?;
    if docker::runs_cale(stack).await.map_err(ApiError::Docker)? {
        return Err(ApiError::OwnContainer);
    }
    let compose = match reach_files(state, environment, stack).await {
        Ok(files) => files.read_compose().await,
        Err(ApiError::File(error)) => Err(error),
        // Containers without the labels about their files.
        Err(ApiError::NotFound) => return Ok(()),
        Err(error) => return Err(error),
    };
    if compose.is_ok() {
        return Err(ApiError::BadRequest(
            "Cale can read the files of this stack, there is no need to generate them".to_owned(),
        ));
    }
    Ok(())
}

/// The last deployment, `null` when there was none since Cale started.
pub async fn deployment(
    State(state): State<AppState>,
    Path((environment, stack)): Path<(String, String)>,
) -> Result<Json<Option<Deployment>>, ApiError> {
    require_local(&environment)?;
    Ok(Json(state.deployments.latest(&stack)))
}

pub async fn history(
    State(state): State<AppState>,
    Path((environment, stack)): Path<(String, String)>,
) -> Result<Json<Vec<history::Entry>>, ApiError> {
    require_local(&environment)?;
    Ok(Json(history::list(&state.db, &stack).await?))
}

pub async fn history_entry(
    State(state): State<AppState>,
    Path((environment, stack, id)): Path<(String, String, i64)>,
) -> Result<Json<history::Details>, ApiError> {
    require_local(&environment)?;
    history::find(&state.db, &state.cipher, &stack, id)
        .await?
        .map(Json)
        .ok_or(ApiError::NotFound)
}

#[derive(Deserialize)]
pub struct ActionBody {
    action: Action,
}

/// Only starts the action, `deployment` tells how it goes.
pub async fn control_stack(
    State(state): State<AppState>,
    Extension(user): Extension<User>,
    Path((environment, stack)): Path<(String, String)>,
    JsonBody(ActionBody { action }): JsonBody<ActionBody>,
) -> Result<StatusCode, ApiError> {
    let operation = match action {
        Action::Deploy => Operation::Deploy { pull: false },
        Action::Update => Operation::Deploy { pull: true },
        Action::Start => Operation::Start,
        Action::Stop => Operation::Stop,
        Action::Restart => Operation::Restart,
        Action::Remove => Operation::Remove,
        Action::Rollback | Action::Save => {
            return Err(ApiError::BadRequest(
                "To roll back, choose a version in the history".to_owned(),
            ));
        }
    };

    let files = find_files(&state, &environment, &stack).await?;
    if docker::runs_cale(&stack).await.map_err(ApiError::Docker)? {
        return Err(ApiError::OwnContainer);
    }
    // Reading the files first also gives a clearer error than Compose when they are not mounted.
    let snapshot = if matches!(action, Action::Deploy | Action::Update) {
        locate::reach(&files, &state.data_dir)
            .await
            .map_err(ApiError::File)?;
        Some(files.clone().snapshot().await.map_err(ApiError::File)?)
    } else {
        None
    };

    let running = state
        .deployments
        .start(stack.clone(), operation, files, state.stops.clone())
        .ok_or(ApiError::AlreadyDeploying)?;
    if let Some(snapshot) = snapshot {
        // In the background, so it is saved even if the browser is closed.
        tokio::spawn(history::record(
            state,
            stack,
            action,
            user.username,
            snapshot,
            running,
        ));
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Only starts the rollback, `deployment` tells how it goes.
pub async fn rollback(
    State(state): State<AppState>,
    Extension(user): Extension<User>,
    Path((environment, stack, id)): Path<(String, String, i64)>,
) -> Result<StatusCode, ApiError> {
    let files = reach_files(&state, &environment, &stack).await?;
    if docker::runs_cale(&stack).await.map_err(ApiError::Docker)? {
        return Err(ApiError::OwnContainer);
    }
    let latest = state.deployments.latest(&stack);
    if latest.is_some_and(|deployment| deployment.status == Status::Running) {
        return Err(ApiError::AlreadyDeploying);
    }

    let version = history::version(&state, &stack, id).await?;
    if !files.matches(&version.files) {
        return Err(ApiError::BadRequest(
            "This version used files at other paths, it cannot be restored".to_owned(),
        ));
    }
    let current = files.clone().snapshot().await.map_err(ApiError::File)?;
    history::save_current(&state, &stack, &user.username, &current).await?;

    let restored = version.files.clone();
    let operation = Operation::Rollback(version);
    let running = state
        .deployments
        .start(stack.clone(), operation, files, state.stops.clone())
        .ok_or(ApiError::AlreadyDeploying)?;
    tokio::spawn(history::record(
        state,
        stack,
        Action::Rollback,
        user.username,
        restored,
        running,
    ));
    Ok(StatusCode::NO_CONTENT)
}

fn require_local(environment: &str) -> Result<(), ApiError> {
    if environment == LOCAL {
        Ok(())
    } else {
        Err(ApiError::NotFound)
    }
}

/// Lists the volumes left behind by a stack: not in its files anymore, nor in a container.
pub async fn unused_volumes(
    State(state): State<AppState>,
    Path((environment, stack)): Path<(String, String)>,
) -> Result<Json<Vec<Volume>>, ApiError> {
    Ok(Json(find_unused_volumes(&state, &environment, &stack).await?))
}

pub async fn remove_volume(
    State(state): State<AppState>,
    Path((environment, stack, volume)): Path<(String, String, String)>,
) -> Result<StatusCode, ApiError> {
    let latest = state.deployments.latest(&stack);
    if latest.is_some_and(|deployment| deployment.status == Status::Running) {
        return Err(ApiError::AlreadyDeploying);
    }
    // Checked again, the files may have changed since the list was shown.
    let unused = find_unused_volumes(&state, &environment, &stack).await?;
    if !unused.iter().any(|unused| unused.name == volume) {
        return Err(ApiError::BadRequest(
            "This volume is used again or already deleted".to_owned(),
        ));
    }
    docker::remove_volume(&volume)
        .await
        .map_err(ApiError::Docker)?;
    Ok(StatusCode::NO_CONTENT)
}

async fn find_unused_volumes(
    state: &AppState,
    environment: &str,
    stack: &str,
) -> Result<Vec<Volume>, ApiError> {
    let files = reach_files(state, environment, stack).await?;
    let configured = deployments::configured_volumes(stack, &files)
        .await?
        .ok_or_else(|| {
            ApiError::BadRequest("The files of this stack are not valid".to_owned())
        })?;
    docker::unused_volumes(stack, &configured)
        .await
        .map_err(ApiError::Docker)
}

/// Same as `find_files`, for requests that read or write the files.
async fn reach_files(
    state: &AppState,
    environment: &str,
    stack: &str,
) -> Result<StackFiles, ApiError> {
    let files = find_files(state, environment, stack).await?;
    locate::reach(&files, &state.data_dir)
        .await
        .map_err(ApiError::File)?;
    Ok(files)
}

/// Asks Docker first, then falls back on what Cale remembers of a removed stack.
async fn find_files(
    state: &AppState,
    environment: &str,
    stack: &str,
) -> Result<StackFiles, ApiError> {
    require_local(environment)?;
    let files = docker::find_stack_files(stack)
        .await
        .map_err(ApiError::Docker)?;
    match (files, stacks::find(&state.db, stack).await?) {
        (Some(files), Some(known)) if known.is_replacing(&files) => Ok(known.files),
        (Some(files), _) => Ok(files),
        (None, Some(known)) => Ok(known.files),
        (None, None) => Err(ApiError::NotFound),
    }
}
