//! Reads and edits the compose files and the .env file of a stack, on the Docker host.

use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt, chown},
    path::{Path, PathBuf},
};

use serde::Serialize;
use tokio::task::spawn_blocking;

const MAX_SIZE: u64 = 1024 * 1024;

/// Where Compose found the files of a stack.
#[derive(Clone)]
pub struct StackFiles {
    pub working_dir: PathBuf,
    pub config_files: Vec<PathBuf>,
    /// Files given with `--env-file`. When empty, Compose reads `.env` by itself.
    pub env_files: Vec<PathBuf>,
    /// Whether this Cale runs in a container of the stack.
    pub runs_cale: bool,
}

#[derive(Serialize)]
pub struct ComposeFile {
    path: PathBuf,
    content: String,
}

#[derive(Serialize)]
pub struct EnvFile {
    path: PathBuf,
    /// Missing when the stack has no .env file.
    content: Option<String>,
}

pub enum FileError {
    Access { path: PathBuf, error: io::Error },
    /// The file is not the one the edit was based on.
    Changed,
    /// The path is not one of the compose files of the stack.
    Unknown,
}

impl StackFiles {
    pub async fn read_compose(self) -> Result<Vec<ComposeFile>, FileError> {
        blocking(move || {
            self.config_files
                .into_iter()
                .map(|path| match read_text(&path) {
                    Ok(content) => Ok(ComposeFile { path, content }),
                    Err(error) => Err(FileError::Access { path, error }),
                })
                .collect()
        })
        .await
    }

    /// `previous` is the content the edit started from.
    pub async fn write_compose(
        self,
        path: PathBuf,
        content: String,
        previous: String,
    ) -> Result<(), FileError> {
        // The path comes from the client, which must not be able to write anywhere else.
        if !self.config_files.contains(&path) {
            return Err(FileError::Unknown);
        }

        blocking(move || {
            let result = match read_text(&path) {
                Ok(current) if current != previous => return Err(FileError::Changed),
                Ok(_) => fs::write(&path, content),
                Err(error) => Err(error),
            };
            result.map_err(|error| FileError::Access { path, error })
        })
        .await
    }

    pub async fn read_env(self) -> Result<EnvFile, FileError> {
        blocking(move || read_env(&self.working_dir)).await
    }

    /// `previous` is the content the edit started from, `None` when there was no file.
    pub async fn write_env(
        self,
        content: String,
        previous: Option<String>,
    ) -> Result<(), FileError> {
        blocking(move || {
            let current = read_env(&self.working_dir)?;
            if current.content != previous {
                return Err(FileError::Changed);
            }

            let path = current.path;
            let result = if previous.is_some() {
                // Written in place, which keeps the owner and the permissions of the file.
                fs::write(&path, content)
            } else {
                create_private(&path, &self.working_dir, &content)
            };
            result.map_err(|error| FileError::Access { path, error })
        })
        .await
    }
}

fn read_env(working_dir: &Path) -> Result<EnvFile, FileError> {
    // Without this, a folder that is not mounted looks like a stack without a .env file.
    if let Err(error) = fs::read_dir(working_dir) {
        let path = working_dir.to_owned();
        return Err(FileError::Access { path, error });
    }

    let path = working_dir.join(".env");
    match read_text(&path) {
        Ok(content) => Ok(EnvFile {
            path,
            content: Some(content),
        }),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(EnvFile {
            path,
            content: None,
        }),
        Err(error) => Err(FileError::Access { path, error }),
    }
}

/// These paths come from container labels, so they may point to anything.
fn read_text(path: &Path) -> io::Result<String> {
    let metadata = fs::metadata(path)?;
    if !metadata.is_file() || metadata.len() > MAX_SIZE {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "not a regular file, or larger than 1 MB",
        ));
    }
    fs::read_to_string(path)
}

/// A .env file usually holds secrets, so only its owner can read it.
fn create_private(path: &Path, working_dir: &Path, content: &str) -> io::Result<()> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    file.write_all(content.as_bytes())?;

    // Cale often runs as root in its container: hand the file over to whoever owns the stack.
    let owner = fs::metadata(working_dir)?;
    if let Err(error) = chown(path, Some(owner.uid()), Some(owner.gid())) {
        tracing::warn!("could not change the owner of {}: {error}", path.display());
    }
    Ok(())
}

async fn blocking<T: Send + 'static>(
    task: impl FnOnce() -> Result<T, FileError> + Send + 'static,
) -> Result<T, FileError> {
    spawn_blocking(task).await.expect("file task panicked")
}
