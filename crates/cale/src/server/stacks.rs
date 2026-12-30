//! Remembers where the files of each stack are.

use std::collections::BTreeMap;

use sqlx::SqlitePool;

use crate::stack_files::{StackFiles, join_paths};

type Row = (String, String, String, String, Option<String>);

pub struct KnownStack {
    pub files: StackFiles,
    /// Compose files these ones were generated to replace.
    replaces: Option<String>,
}

impl KnownStack {
    /// Whether to use the remembered files instead of these ones, found in the labels.
    pub fn is_replacing(&self, labels: &StackFiles) -> bool {
        self.replaces.as_deref() == Some(join_paths(&labels.config_files).as_str())
    }
}

pub async fn all(db: &SqlitePool) -> sqlx::Result<BTreeMap<String, KnownStack>> {
    let rows: Vec<Row> =
        sqlx::query_as("SELECT name, working_dir, config_files, env_files, replaces FROM stacks")
            .fetch_all(db)
            .await?;
    Ok(rows.into_iter().map(from_row).collect())
}

pub async fn find(db: &SqlitePool, name: &str) -> sqlx::Result<Option<KnownStack>> {
    let row: Option<Row> = sqlx::query_as(
        "SELECT name, working_dir, config_files, env_files, replaces FROM stacks WHERE name = ?",
    )
    .bind(name)
    .fetch_optional(db)
    .await?;
    Ok(row.map(|row| from_row(row).1))
}

pub async fn remember(db: &SqlitePool, name: &str, files: &StackFiles) -> sqlx::Result<()> {
    save(db, name, files, None).await
}

/// Remembers generated files. `replaced` are the ones in the labels of the containers.
pub async fn replace(
    db: &SqlitePool,
    name: &str,
    files: &StackFiles,
    replaced: Option<&StackFiles>,
) -> sqlx::Result<()> {
    let replaces = replaced.map(|replaced| join_paths(&replaced.config_files));
    save(db, name, files, replaces).await
}

async fn save(
    db: &SqlitePool,
    name: &str,
    files: &StackFiles,
    replaces: Option<String>,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO stacks (name, working_dir, config_files, env_files, replaces)
         VALUES (?, ?, ?, ?, ?)
         ON CONFLICT (name) DO UPDATE SET
             working_dir = excluded.working_dir,
             config_files = excluded.config_files,
             env_files = excluded.env_files,
             replaces = excluded.replaces",
    )
    .bind(name)
    .bind(files.working_dir.to_string_lossy().into_owned())
    .bind(join_paths(&files.config_files))
    .bind(join_paths(&files.env_files))
    .bind(replaces)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn forget(db: &SqlitePool, name: &str) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM stacks WHERE name = ?")
        .bind(name)
        .execute(db)
        .await?;
    Ok(())
}

fn from_row(row: Row) -> (String, KnownStack) {
    let (name, working_dir, config_files, env_files, replaces) = row;
    let files = StackFiles::new(&working_dir, &config_files, &env_files);
    (name, KnownStack { files, replaces })
}
