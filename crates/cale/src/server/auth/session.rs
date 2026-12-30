use axum::http::HeaderMap;
use axum_extra::extract::{
    CookieJar,
    cookie::{Cookie, SameSite},
};
use sha2::{Digest, Sha256};
use sqlx::SqlitePool;
use time::Duration;

use super::User;

const COOKIE_NAME: &str = "cale_session";
const LIFETIME: Duration = Duration::days(30);

pub async fn create(
    db: &SqlitePool,
    jar: CookieJar,
    headers: &HeaderMap,
    user_id: i64,
) -> anyhow::Result<CookieJar> {
    sqlx::query("DELETE FROM sessions WHERE expires_at <= unixepoch()")
        .execute(db)
        .await?;

    let token = random_hex::<32>()?;
    sqlx::query(
        "INSERT INTO sessions (token_hash, user_id, expires_at) VALUES (?, ?, unixepoch() + ?)",
    )
    .bind(hash_token(&token))
    .bind(user_id)
    .bind(LIFETIME.whole_seconds())
    .execute(db)
    .await?;

    // Browsers drop `Secure` cookies over plain HTTP, so it is only set behind an HTTPS proxy.
    let is_https = headers
        .get("x-forwarded-proto")
        .is_some_and(|proto| proto.as_bytes() == b"https");

    let cookie = Cookie::build((COOKIE_NAME, token))
        .path("/")
        .http_only(true)
        .same_site(SameSite::Strict)
        .secure(is_https)
        .max_age(LIFETIME);
    Ok(jar.add(cookie))
}

pub async fn find_user(db: &SqlitePool, jar: &CookieJar) -> sqlx::Result<Option<User>> {
    let Some(cookie) = jar.get(COOKIE_NAME) else {
        return Ok(None);
    };

    sqlx::query_as(
        "SELECT users.id, users.username
         FROM sessions JOIN users ON users.id = sessions.user_id
         WHERE sessions.token_hash = ? AND sessions.expires_at > unixepoch()",
    )
    .bind(hash_token(cookie.value()))
    .fetch_optional(db)
    .await
}

pub async fn revoke(db: &SqlitePool, jar: CookieJar) -> sqlx::Result<CookieJar> {
    if let Some(cookie) = jar.get(COOKIE_NAME) {
        sqlx::query("DELETE FROM sessions WHERE token_hash = ?")
            .bind(hash_token(cookie.value()))
            .execute(db)
            .await?;
    }
    Ok(jar.remove(Cookie::build(COOKIE_NAME).path("/")))
}

pub fn random_hex<const N: usize>() -> anyhow::Result<String> {
    let mut bytes = [0u8; N];
    getrandom::fill(&mut bytes)?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// Tokens are long and random, so a plain SHA-256 is enough, unlike for passwords.
pub fn hash_token(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}
