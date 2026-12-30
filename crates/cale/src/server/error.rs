use std::borrow::Cow;

use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;

use crate::stack_files::FileError;

pub enum ApiError {
    NotFound,
    MethodNotAllowed,
    BadRequest(String),
    Unauthorized,
    InvalidCredentials,
    WrongPassword,
    InvalidSetupCode,
    UsernameTaken,
    TooManyAttempts,
    Docker(bollard::errors::Error),
    File(FileError),
    StackExists,
    AlreadyDeploying,
    OwnContainer,
    AgentOffline,
    AgentConnected,
    Internal(anyhow::Error),
}

/// Lets handlers use `?` on any error, which then becomes a 500.
impl<E: Into<anyhow::Error>> From<E> for ApiError {
    fn from(error: E) -> Self {
        Self::Internal(error.into())
    }
}

#[derive(Serialize)]
struct ErrorBody {
    code: &'static str,
    message: Cow<'static, str>,
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, code, message): (_, _, Cow<'static, str>) = match self {
            Self::NotFound | Self::File(FileError::Unknown) => (
                StatusCode::NOT_FOUND,
                "not_found",
                "Resource not found".into(),
            ),
            Self::MethodNotAllowed => (
                StatusCode::METHOD_NOT_ALLOWED,
                "method_not_allowed",
                "Method not allowed".into(),
            ),
            Self::BadRequest(message) => {
                (StatusCode::BAD_REQUEST, "bad_request", message.into())
            }
            Self::Unauthorized => (
                StatusCode::UNAUTHORIZED,
                "unauthorized",
                "You are not logged in".into(),
            ),
            Self::InvalidCredentials => (
                StatusCode::UNAUTHORIZED,
                "invalid_credentials",
                "Wrong username or password".into(),
            ),
            // Not a 401, the session itself is valid.
            Self::WrongPassword => (
                StatusCode::FORBIDDEN,
                "wrong_password",
                "This is not your current password".into(),
            ),
            Self::InvalidSetupCode => (
                StatusCode::FORBIDDEN,
                "invalid_setup_code",
                "Wrong setup code, check the server logs".into(),
            ),
            Self::UsernameTaken => (
                StatusCode::CONFLICT,
                "username_taken",
                "This username is already taken".into(),
            ),
            Self::TooManyAttempts => (
                StatusCode::TOO_MANY_REQUESTS,
                "too_many_attempts",
                "Too many attempts, try again in a minute".into(),
            ),
            // Docker answered, its message tells what went wrong, such as a port already in use.
            Self::Docker(bollard::errors::Error::DockerResponseServerError { message, .. }) => {
                (StatusCode::CONFLICT, "docker_error", message.into())
            }
            Self::Docker(error) => {
                tracing::warn!("docker request failed: {error}");
                (
                    StatusCode::BAD_GATEWAY,
                    "docker_unavailable",
                    "Cannot reach Docker. Check that it is running and that Cale can access its socket.".into(),
                )
            }
            Self::File(FileError::Access { path, error }) => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "file_unavailable",
                format!(
                    "Cannot access {}: {error}. If Cale runs in a container, mount this folder at the same path.",
                    path.display()
                )
                .into(),
            ),
            Self::File(FileError::NotMounted { path, folder }) => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "file_not_mounted",
                format!(
                    "Cale found {} but cannot open it. To give access to it, add this line to the volumes in the compose.yaml of Cale on this machine, then run docker compose up -d there: - {folder}:{folder}",
                    path.display(),
                    folder = folder.display()
                )
                .into(),
            ),
            Self::File(FileError::Changed) => (
                StatusCode::CONFLICT,
                "file_changed",
                "This file was changed outside of Cale since you opened it".into(),
            ),
            Self::StackExists => (
                StatusCode::CONFLICT,
                "stack_exists",
                "A stack or a folder with this name already exists".into(),
            ),
            Self::AlreadyDeploying => (
                StatusCode::CONFLICT,
                "already_deploying",
                "Another action is already running on this stack".into(),
            ),
            Self::OwnContainer => (
                StatusCode::CONFLICT,
                "own_container",
                "Cale itself runs here and would stop halfway. Use docker compose on the host instead.".into(),
            ),
            Self::AgentOffline => (
                StatusCode::BAD_GATEWAY,
                "agent_offline",
                "This machine is not connected. Check that its agent is running and can reach Cale.".into(),
            ),
            Self::AgentConnected => (
                StatusCode::CONFLICT,
                "agent_connected",
                "An agent is already connected with this token".into(),
            ),
            Self::Internal(error) => {
                // Details stay in the logs, clients only get a generic message.
                tracing::error!("internal error: {error:#}");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "internal",
                    "Internal server error".into(),
                )
            }
        };

        (status, Json(ErrorBody { code, message })).into_response()
    }
}
