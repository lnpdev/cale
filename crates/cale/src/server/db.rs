use std::{fs::DirBuilder, os::unix::fs::DirBuilderExt, path::Path};

use anyhow::Context;
use sqlx::{
    SqlitePool,
    sqlite::{SqliteConnectOptions, SqliteJournalMode},
};

pub async fn open(data_dir: &Path) -> anyhow::Result<SqlitePool> {
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(data_dir)
        .with_context(|| format!("failed to create {}", data_dir.display()))?;

    let path = data_dir.join("cale.db");
    let options = SqliteConnectOptions::new()
        .filename(&path)
        .create_if_missing(true)
        .foreign_keys(true)
        .journal_mode(SqliteJournalMode::Wal);

    let db = SqlitePool::connect_with(options)
        .await
        .with_context(|| format!("failed to open {}", path.display()))?;

    sqlx::migrate!()
        .run(&db)
        .await
        .context("failed to migrate the database")?;

    Ok(db)
}
