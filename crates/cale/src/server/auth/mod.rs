mod limiter;
mod password;
mod session;
mod setup_code;

use std::net::SocketAddr;

use anyhow::Context;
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

pub use self::session::{hash_token, random_hex};
use self::{limiter::LoginLimiter, setup_code::SetupCode};
use super::{AppState, agents::USER_HEADER, error::ApiError, extract::JsonBody};

const MIN_PASSWORD_LENGTH: usize = 12;
const MAX_USERNAME_LENGTH: usize = 32;

pub struct Auth {
    setup_code: SetupCode,
    /// Checked when the username is unknown, so response times do not reveal valid ones.
    dummy_password_hash: String,
    limiter: LoginLimiter,
}

impl Auth {
    pub async fn new() -> anyhow::Result<Self> {
        Ok(Self {
            setup_code: SetupCode::default(),
            dummy_password_hash: password::hash(session::random_hex::<16>()?).await?,
            limiter: LoginLimiter::default(),
        })
    }
}

#[derive(Clone, Serialize, FromRow)]
pub struct User {
    id: i64,
    pub username: String,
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

/// On agents, the server already checked the session and tells who the user is.
/// Accounts only exist on the server, so the id means nothing here.
pub async fn trust_server(mut request: Request, next: Next) -> Result<Response, ApiError> {
    let username = request
        .headers()
        .get(USER_HEADER)
        .and_then(|value| value.to_str().ok())
        .ok_or(ApiError::Unauthorized)?
        .to_owned();
    request.extensions_mut().insert(User { id: 0, username });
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

/// Called when the register page opens, the code itself is never sent to the client.
pub async fn print_setup_code(State(state): State<AppState>) -> Result<StatusCode, ApiError> {
    state.auth.setup_code.print()?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct RegisterBody {
    code: String,
    username: String,
    password: String,
}

pub async fn register(
    State(state): State<AppState>,
    headers: HeaderMap,
    jar: CookieJar,
    JsonBody(body): JsonBody<RegisterBody>,
) -> Result<(StatusCode, CookieJar, Json<User>), ApiError> {
    if !state.auth.setup_code.matches(body.code.trim()) {
        return Err(ApiError::InvalidSetupCode);
    }

    let username = body.username.trim();
    validate_username(username)?;
    validate_password(&body.password)?;
    let password_hash = password::hash(body.password).await?;

    let user: Option<User> = sqlx::query_as(
        "INSERT INTO users (username, password_hash) VALUES (?, ?)
         ON CONFLICT (username) DO NOTHING
         RETURNING id, username",
    )
    .bind(username)
    .bind(password_hash)
    .fetch_optional(&state.db)
    .await?;
    let user = user.ok_or(ApiError::UsernameTaken)?;
    state.auth.setup_code.clear();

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

#[derive(Deserialize)]
pub struct PasswordBody {
    current: String,
    password: String,
}

/// Logs out every other device.
pub async fn change_password(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Extension(user): Extension<User>,
    headers: HeaderMap,
    jar: CookieJar,
    JsonBody(body): JsonBody<PasswordBody>,
) -> Result<(StatusCode, CookieJar), ApiError> {
    validate_password(&body.password)?;
    // A stolen session must not allow to guess the password.
    if !state.auth.limiter.try_acquire(peer.ip()) {
        return Err(ApiError::TooManyAttempts);
    }

    let current_hash: String = sqlx::query_scalar("SELECT password_hash FROM users WHERE id = ?")
        .bind(user.id)
        .fetch_one(&state.db)
        .await?;
    if !password::verify(body.current, current_hash).await? {
        return Err(ApiError::WrongPassword);
    }

    state.auth.limiter.reset(peer.ip());
    set_password(&state.db, user.id, body.password).await?;
    let jar = session::create(&state.db, jar, &headers, user.id).await?;
    Ok((StatusCode::NO_CONTENT, jar))
}

/// For someone locked out, run from the command line. Returns the new password.
pub async fn reset_password(db: &SqlitePool, username: &str) -> anyhow::Result<String> {
    let id: Option<i64> = sqlx::query_scalar("SELECT id FROM users WHERE username = ?")
        .bind(username)
        .fetch_optional(db)
        .await?;
    let id = id.with_context(|| format!("there is no account named {username}"))?;

    let password = session::random_hex::<12>()?;
    set_password(db, id, password.clone()).await?;
    Ok(password)
}

/// Also ends every session of the user.
async fn set_password(db: &SqlitePool, user_id: i64, password: String) -> anyhow::Result<()> {
    let password_hash = password::hash(password).await?;
    let mut transaction = db.begin().await?;
    sqlx::query("UPDATE users SET password_hash = ? WHERE id = ?")
        .bind(password_hash)
        .bind(user_id)
        .execute(&mut *transaction)
        .await?;
    sqlx::query("DELETE FROM sessions WHERE user_id = ?")
        .bind(user_id)
        .execute(&mut *transaction)
        .await?;
    transaction.commit().await?;
    Ok(())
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
