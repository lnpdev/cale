//! Keeps what was deployed, by whom, and how it went.

use std::path::PathBuf;

use serde::Serialize;
use sqlx::{FromRow, SqlitePool};
use tokio::task::JoinHandle;

use super::{AppState, cipher::Cipher, error::ApiError};
use crate::{
    deployments::{Action, Deployment, Status, Version},
    docker::{self, UsedImage},
    stack_files::{Snapshot, TextFile},
};

/// Older deployments of a stack are deleted.
const MAX_ENTRIES: i64 = 50;

#[derive(Serialize, FromRow)]
pub struct Entry {
    id: i64,
    action: Action,
    username: String,
    status: Status,
    /// Unix times in seconds.
    started_at: i64,
    finished_at: Option<i64>,
}

#[derive(Serialize)]
pub struct Details {
    #[serde(flatten)]
    entry: Entry,
    log: String,
    compose: Vec<TextFile>,
    env: Vec<EnvSummary>,
    images: Vec<UsedImage>,
}

/// Values are often secrets, so they never leave the server.
#[derive(Serialize)]
struct EnvSummary {
    path: PathBuf,
    /// Missing when the file cannot be decrypted.
    variables: Option<Vec<String>>,
}

/// To call on startup: whatever was running stopped with the previous process.
pub async fn mark_interrupted(db: &SqlitePool) -> sqlx::Result<()> {
    sqlx::query("UPDATE deployments SET status = ? WHERE status = ?")
        .bind(Status::Interrupted)
        .bind(Status::Running)
        .execute(db)
        .await?;
    Ok(())
}

/// Saves a deployment that just started, then waits for its result.
pub async fn record(
    state: AppState,
    stack: String,
    action: Action,
    username: String,
    files: Snapshot,
    running: JoinHandle<Option<Deployment>>,
) {
    let result = async {
        let id = insert(&state, &stack, action, Status::Running, &username, &files).await?;
        let (status, log) = match running.await {
            Ok(Some(deployment)) => (deployment.status, deployment.log),
            _ => (Status::Failed, String::new()),
        };
        let images = if status == Status::Succeeded {
            docker::used_images(&stack).await.unwrap_or_default()
        } else {
            Vec::new()
        };
        finish(&state.db, id, status, &log, &images).await
    };
    // The deployment itself does not depend on this.
    if let Err(error) = result.await {
        tracing::error!("failed to save a deployment of {stack}: {error:#}");
    }
}

/// Keeps the current files of a stack before they are replaced, unless the last
/// deployment that worked already has them.
pub async fn save_current(
    state: &AppState,
    stack: &str,
    username: &str,
    current: &Snapshot,
) -> anyhow::Result<()> {
    let latest: Option<i64> = sqlx::query_scalar(
        "SELECT id FROM deployments WHERE stack = ? AND status = ? ORDER BY id DESC LIMIT 1",
    )
    .bind(stack)
    .bind(Status::Succeeded)
    .fetch_optional(&state.db)
    .await?;
    if let Some(id) = latest
        && let Some(saved) = snapshot(&state.db, &state.cipher, id).await?
        && saved.is_same(current)
    {
        return Ok(());
    }

    let action = Action::Save;
    insert(state, stack, action, Status::Succeeded, username, current).await?;
    Ok(())
}

/// What a deployment that succeeded used, to roll back to it.
pub async fn version(state: &AppState, stack: &str, id: i64) -> Result<Version, ApiError> {
    let status: Option<Status> =
        sqlx::query_scalar("SELECT status FROM deployments WHERE id = ? AND stack = ?")
            .bind(id)
            .bind(stack)
            .fetch_optional(&state.db)
            .await?;
    match status {
        None => return Err(ApiError::NotFound),
        Some(Status::Succeeded) => {}
        Some(_) => {
            return Err(ApiError::BadRequest(
                "This deployment did not succeed, choose another one".to_owned(),
            ));
        }
    }

    let files = snapshot(&state.db, &state.cipher, id)
        .await?
        .ok_or_else(|| {
            ApiError::BadRequest(
                "The .env file of this version cannot be decrypted, the key of Cale has changed"
                    .to_owned(),
            )
        })?;
    let images = images(&state.db, id).await?;
    Ok(Version { files, images })
}

/// Returns `None` when a file cannot be decrypted.
async fn snapshot(db: &SqlitePool, cipher: &Cipher, id: i64) -> sqlx::Result<Option<Snapshot>> {
    let mut snapshot = Snapshot {
        compose: Vec::new(),
        env: Vec::new(),
    };
    for (kind, path, content) in files(db, id).await? {
        let path = PathBuf::from(path);
        if kind == "env" {
            let Some(content) = cipher.decrypt(&content) else {
                return Ok(None);
            };
            snapshot.env.push(TextFile { path, content });
        } else {
            let content = String::from_utf8_lossy(&content).into_owned();
            snapshot.compose.push(TextFile { path, content });
        }
    }
    Ok(Some(snapshot))
}

/// Kind, path and stored content of each file.
async fn files(db: &SqlitePool, id: i64) -> sqlx::Result<Vec<(String, String, Vec<u8>)>> {
    sqlx::query_as(
        "SELECT kind, path, content FROM deployment_files WHERE deployment_id = ? ORDER BY rowid",
    )
    .bind(id)
    .fetch_all(db)
    .await
}

async fn images(db: &SqlitePool, id: i64) -> sqlx::Result<Vec<UsedImage>> {
    sqlx::query_as(
        "SELECT service, image, image_id, digest FROM deployment_images
         WHERE deployment_id = ? ORDER BY service",
    )
    .bind(id)
    .fetch_all(db)
    .await
}

async fn insert(
    state: &AppState,
    stack: &str,
    action: Action,
    status: Status,
    username: &str,
    files: &Snapshot,
) -> anyhow::Result<i64> {
    let mut transaction = state.db.begin().await?;
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO deployments (stack, action, username, status) VALUES (?, ?, ?, ?)
         RETURNING id",
    )
    .bind(stack)
    .bind(action)
    .bind(username)
    .bind(status)
    .fetch_one(&mut *transaction)
    .await?;

    let mut rows = Vec::new();
    for file in &files.compose {
        rows.push(("compose", &file.path, file.content.clone().into_bytes()));
    }
    for file in &files.env {
        rows.push(("env", &file.path, state.cipher.encrypt(&file.content)?));
    }
    for (kind, path, content) in rows {
        sqlx::query(
            "INSERT INTO deployment_files (deployment_id, kind, path, content) VALUES (?, ?, ?, ?)",
        )
        .bind(id)
        .bind(kind)
        .bind(path.to_string_lossy().into_owned())
        .bind(content)
        .execute(&mut *transaction)
        .await?;
    }

    sqlx::query(
        "DELETE FROM deployments WHERE stack = ? AND id NOT IN
             (SELECT id FROM deployments WHERE stack = ? ORDER BY id DESC LIMIT ?)",
    )
    .bind(stack)
    .bind(stack)
    .bind(MAX_ENTRIES)
    .execute(&mut *transaction)
    .await?;

    transaction.commit().await?;
    Ok(id)
}

async fn finish(
    db: &SqlitePool,
    id: i64,
    status: Status,
    log: &str,
    images: &[UsedImage],
) -> anyhow::Result<()> {
    let mut transaction = db.begin().await?;
    let updated = sqlx::query(
        "UPDATE deployments SET status = ?, log = ?, finished_at = unixepoch() WHERE id = ?",
    )
    .bind(status)
    .bind(log)
    .bind(id)
    .execute(&mut *transaction)
    .await?;
    // The history may have been deleted in the meantime.
    if updated.rows_affected() == 0 {
        return Ok(());
    }

    for image in images {
        sqlx::query(
            "INSERT INTO deployment_images (deployment_id, service, image, image_id, digest)
             VALUES (?, ?, ?, ?, ?)",
        )
        .bind(id)
        .bind(&image.service)
        .bind(&image.image)
        .bind(&image.image_id)
        .bind(&image.digest)
        .execute(&mut *transaction)
        .await?;
    }
    transaction.commit().await?;
    Ok(())
}

/// Newest first.
pub async fn list(db: &SqlitePool, stack: &str) -> sqlx::Result<Vec<Entry>> {
    sqlx::query_as(
        "SELECT id, action, username, status, started_at, finished_at
         FROM deployments WHERE stack = ? ORDER BY id DESC",
    )
    .bind(stack)
    .fetch_all(db)
    .await
}

pub async fn find(
    db: &SqlitePool,
    cipher: &Cipher,
    stack: &str,
    id: i64,
) -> sqlx::Result<Option<Details>> {
    let entry: Option<Entry> = sqlx::query_as(
        "SELECT id, action, username, status, started_at, finished_at
         FROM deployments WHERE id = ? AND stack = ?",
    )
    .bind(id)
    .bind(stack)
    .fetch_optional(db)
    .await?;
    let Some(entry) = entry else {
        return Ok(None);
    };

    let log: String = sqlx::query_scalar("SELECT log FROM deployments WHERE id = ?")
        .bind(id)
        .fetch_one(db)
        .await?;
    let images = images(db, id).await?;

    let mut compose = Vec::new();
    let mut env = Vec::new();
    for (kind, path, content) in files(db, id).await? {
        let path = PathBuf::from(path);
        if kind == "env" {
            let variables = cipher.decrypt(&content).map(|text| variable_names(&text));
            env.push(EnvSummary { path, variables });
        } else {
            let content = String::from_utf8_lossy(&content).into_owned();
            compose.push(TextFile { path, content });
        }
    }
    Ok(Some(Details {
        entry,
        log,
        compose,
        env,
        images,
    }))
}

pub async fn delete(db: &SqlitePool, stack: &str) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM deployments WHERE stack = ?")
        .bind(stack)
        .execute(db)
        .await?;
    Ok(())
}

/// Lists the variables of a .env file. Quoted values can span several lines, those are
/// skipped until the closing quote so that no part of a secret is taken for a name.
fn variable_names(env: &str) -> Vec<String> {
    let closes = |text: &str, quote: char| text.replace("\\\"", "").contains(quote);

    let mut names = Vec::new();
    let mut open_quote = None;
    for line in env.lines() {
        if let Some(quote) = open_quote {
            if closes(line, quote) {
                open_quote = None;
            }
            continue;
        }

        let line = line.trim_start();
        if line.starts_with('#') {
            continue;
        }
        let Some((name, value)) = line.split_once('=') else {
            continue;
        };
        let name = name.strip_prefix("export ").unwrap_or(name);
        names.push(name.trim().to_owned());

        let value = value.trim_start();
        open_quote = value
            .chars()
            .next()
            .filter(|&first| matches!(first, '"' | '\'') && !closes(&value[1..], first));
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variable_names_never_include_values() {
        let env = "# TOKEN=old\nexport USER=me\nKEY=\"begin\nc2VjcmV0==\nend\"\n\nPORT = '80'\n";
        assert_eq!(variable_names(env), ["USER", "KEY", "PORT"]);
    }
}
