mod limiter;
mod password;
mod session;

use std::net::SocketAddr;

use axum::{
    Extension, Json,
    extract::{ConnectInfo, Request, State},
    http::{HeaderMap, StatusCode},
    middleware::Next,
    response::Response,
};
use axum_extra::extract::CookieJar;
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, SqlitePool};

use self::limiter::LoginLimiter;
use super::{AppState, error::ApiError, extract::JsonBody};

const MIN_PASSWORD_LENGTH: usize = 12;
const MAX_USERNAME_LENGTH: usize = 32;

pub struct Auth {
    /// Hash of the code needed to create the first account, if there was none at startup.
    setup_code_hash: Option<Vec<u8>>,
    /// Checked when the username is unknown, so response times do not reveal valid ones.
    dummy_password_hash: String,
    limiter: LoginLimiter,
}

impl Auth {
    pub async fn new(db: &SqlitePool) -> anyhow::Result<Self> {
        let setup_code_hash = if has_users(db).await? {
            None
        } else {
            let code = session::random_hex::<8>()?;
            tracing::warn!("no account yet, create one with this setup code: {code}");
            Some(session::hash_token(&code))
        };

        Ok(Self {
            setup_code_hash,
            dummy_password_hash: password::hash(session::random_hex::<16>()?).await?,
            limiter: LoginLimiter::default(),
        })
    }
}

#[derive(Clone, Serialize, FromRow)]
pub struct User {
    id: i64,
    username: String,
}

async fn has_users(db: &SqlitePool) -> sqlx::Result<bool> {
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM users)")
        .fetch_one(db)
        .await
}

/// Rejects requests without a valid session, and exposes the `User` to handlers.
pub async fn require_session(
    State(state): State<AppState>,
    jar: CookieJar,
    mut request: Request,
    next: Next,
) -> Result<Response, ApiError> {
    let user = session::find_user(&state.db, &jar)
        .await?
        .ok_or(ApiError::Unauthorized)?;

    request.extensions_mut().insert(user);
    Ok(next.run(request).await)
}

#[derive(Serialize)]
pub struct SetupStatus {
    required: bool,
}

pub async fn setup_status(State(state): State<AppState>) -> Result<Json<SetupStatus>, ApiError> {
    Ok(Json(SetupStatus {
        required: !has_users(&state.db).await?,
    }))
}

#[derive(Deserialize)]
pub struct SetupBody {
    code: String,
    username: String,
    password: String,
}

pub async fn setup(
    State(state): State<AppState>,
    headers: HeaderMap,
    jar: CookieJar,
    JsonBody(body): JsonBody<SetupBody>,
) -> Result<(StatusCode, CookieJar, Json<User>), ApiError> {
    let Some(code_hash) = &state.auth.setup_code_hash else {
        return Err(ApiError::AlreadySetUp);
    };
    if session::hash_token(body.code.trim()) != *code_hash {
        return Err(ApiError::InvalidSetupCode);
    }

    let username = body.username.trim();
    validate_username(username)?;
    validate_password(&body.password)?;
    let password_hash = password::hash(body.password).await?;

    // The condition is part of the insert, so two concurrent setups cannot both succeed.
    let user: Option<User> = sqlx::query_as(
        "INSERT INTO users (username, password_hash)
         SELECT ?, ? WHERE NOT EXISTS (SELECT 1 FROM users)
         RETURNING id, username",
    )
    .bind(username)
    .bind(password_hash)
    .fetch_optional(&state.db)
    .await?;
    let user = user.ok_or(ApiError::AlreadySetUp)?;

    let jar = session::create(&state.db, jar, &headers, user.id).await?;
    Ok((StatusCode::CREATED, jar, Json(user)))
}

#[derive(Deserialize)]
pub struct LoginBody {
    username: String,
    password: String,
}

pub async fn login(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    jar: CookieJar,
    JsonBody(body): JsonBody<LoginBody>,
) -> Result<(CookieJar, Json<User>), ApiError> {
    if !state.auth.limiter.try_acquire(peer.ip()) {
        return Err(ApiError::TooManyAttempts);
    }

    let row: Option<(i64, String, String)> =
        sqlx::query_as("SELECT id, username, password_hash FROM users WHERE username = ?")
            .bind(body.username.trim())
            .fetch_optional(&state.db)
            .await?;
    let (user, password_hash) = match row {
        Some((id, username, hash)) => (Some(User { id, username }), hash),
        None => (None, state.auth.dummy_password_hash.clone()),
    };

    let password_matches = password::verify(body.password, password_hash).await?;
    let user = user
        .filter(|_| password_matches)
        .ok_or(ApiError::InvalidCredentials)?;

    state.auth.limiter.reset(peer.ip());
    let jar = session::create(&state.db, jar, &headers, user.id).await?;
    Ok((jar, Json(user)))
}

pub async fn logout(
    State(state): State<AppState>,
    jar: CookieJar,
) -> Result<(StatusCode, CookieJar), ApiError> {
    let jar = session::revoke(&state.db, jar).await?;
    Ok((StatusCode::NO_CONTENT, jar))
}

pub async fn me(Extension(user): Extension<User>) -> Json<User> {
    Json(user)
}

fn validate_username(username: &str) -> Result<(), ApiError> {
    let valid_chars = username
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));

    if username.is_empty() || username.len() > MAX_USERNAME_LENGTH || !valid_chars {
        return Err(ApiError::BadRequest(format!(
            "Username must be 1 to {MAX_USERNAME_LENGTH} letters, digits, dots, dashes or underscores"
        )));
    }
    Ok(())
}

fn validate_password(password: &str) -> Result<(), ApiError> {
    if password.chars().count() < MIN_PASSWORD_LENGTH {
        return Err(ApiError::BadRequest(format!(
            "Password must be at least {MIN_PASSWORD_LENGTH} characters"
        )));
    }
    Ok(())
}
