use std::path::PathBuf;

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::Deserialize;

use super::{AppState, error::ApiError, extract::JsonBody};
use crate::{
    deployments::Deployment,
    docker::{self, Listing},
    stack_files::{ComposeFile, EnvFile, StackFiles},
};

/// The Docker host Cale itself runs on, the only environment until agents exist.
const LOCAL: &str = "local";

pub async fn stacks(Path(environment): Path<String>) -> Result<Json<Listing>, ApiError> {
    require_local(&environment)?;
    let listing = docker::list_stacks().await.map_err(ApiError::Docker)?;
    Ok(Json(listing))
}

pub async fn compose_files(
    Path((environment, stack)): Path<(String, String)>,
) -> Result<Json<Vec<ComposeFile>>, ApiError> {
    let files = find_files(&environment, &stack).await?;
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
    Path((environment, stack)): Path<(String, String)>,
    JsonBody(body): JsonBody<ComposeBody>,
) -> Result<StatusCode, ApiError> {
    let files = find_files(&environment, &stack).await?;
    files
        .write_compose(body.path, body.content, body.previous)
        .await
        .map_err(ApiError::File)?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn env_file(
    Path((environment, stack)): Path<(String, String)>,
) -> Result<Json<EnvFile>, ApiError> {
    let files = find_files(&environment, &stack).await?;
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
    Path((environment, stack)): Path<(String, String)>,
    JsonBody(body): JsonBody<EnvBody>,
) -> Result<StatusCode, ApiError> {
    let files = find_files(&environment, &stack).await?;
    files
        .write_env(body.content, body.previous)
        .await
        .map_err(ApiError::File)?;
    Ok(StatusCode::NO_CONTENT)
}

/// The last deployment, `null` when there was none since Cale started.
pub async fn deployment(
    State(state): State<AppState>,
    Path((environment, stack)): Path<(String, String)>,
) -> Result<Json<Option<Deployment>>, ApiError> {
    require_local(&environment)?;
    Ok(Json(state.deployments.latest(&stack)))
}

pub async fn deploy(
    State(state): State<AppState>,
    Path((environment, stack)): Path<(String, String)>,
) -> Result<StatusCode, ApiError> {
    let files = find_files(&environment, &stack).await?;
    if files.runs_cale {
        return Err(ApiError::OwnStack);
    }
    // Gives a clearer error than Compose when the files are not mounted.
    files.clone().read_compose().await.map_err(ApiError::File)?;

    if state.deployments.start(stack, files) {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError::AlreadyDeploying)
    }
}

fn require_local(environment: &str) -> Result<(), ApiError> {
    if environment == LOCAL {
        Ok(())
    } else {
        Err(ApiError::NotFound)
    }
}

async fn find_files(environment: &str, stack: &str) -> Result<StackFiles, ApiError> {
    require_local(environment)?;
    docker::find_stack_files(stack)
        .await
        .map_err(ApiError::Docker)?
        .ok_or(ApiError::NotFound)
}
