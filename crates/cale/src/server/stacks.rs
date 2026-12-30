//! Remembers where the files of each stack are.

use std::collections::BTreeMap;

use sqlx::SqlitePool;

use crate::stack_files::{StackFiles, join_paths};

type Row = (String, String, String, String);

pub async fn all(db: &SqlitePool) -> sqlx::Result<BTreeMap<String, StackFiles>> {
    let rows: Vec<Row> =
        sqlx::query_as("SELECT name, working_dir, config_files, env_files FROM stacks")
            .fetch_all(db)
            .await?;
    Ok(rows.into_iter().map(from_row).collect())
}

pub async fn find(db: &SqlitePool, name: &str) -> sqlx::Result<Option<StackFiles>> {
    let row: Option<Row> = sqlx::query_as(
        "SELECT name, working_dir, config_files, env_files FROM stacks WHERE name = ?",
    )
    .bind(name)
    .fetch_optional(db)
    .await?;
    Ok(row.map(|row| from_row(row).1))
}

pub async fn remember(db: &SqlitePool, name: &str, files: &StackFiles) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO stacks (name, working_dir, config_files, env_files) VALUES (?, ?, ?, ?)
         ON CONFLICT (name) DO UPDATE SET
             working_dir = excluded.working_dir,
             config_files = excluded.config_files,
             env_files = excluded.env_files",
    )
    .bind(name)
    .bind(files.working_dir.to_string_lossy().into_owned())
    .bind(join_paths(&files.config_files))
    .bind(join_paths(&files.env_files))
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

fn from_row((name, working_dir, config_files, env_files): Row) -> (String, StackFiles) {
    let files = StackFiles::new(&working_dir, &config_files, &env_files);
    (name, files)
}
