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

/// A .env file usually holds secrets, so only its owner can read it.
const ENV_MODE: u32 = 0o600;

/// Where Compose found the files of a stack.
#[derive(Clone, PartialEq)]
pub struct StackFiles {
    pub working_dir: PathBuf,
    pub config_files: Vec<PathBuf>,
    /// Files given with `--env-file`. When empty, Compose reads `.env` by itself.
    pub env_files: Vec<PathBuf>,
}

#[derive(Clone, PartialEq, Serialize)]
pub struct TextFile {
    pub path: PathBuf,
    pub content: String,
}

/// Content of every file Compose reads for a stack.
#[derive(Clone)]
pub struct Snapshot {
    pub compose: Vec<TextFile>,
    pub env: Vec<TextFile>,
}

impl Snapshot {
    /// An empty .env file means the same as no file for Compose.
    pub fn is_same(&self, other: &Self) -> bool {
        let env = |snapshot: &Self| -> Vec<TextFile> {
            let files = snapshot.env.iter();
            files.filter(|f| !f.content.is_empty()).cloned().collect()
        };
        self.compose == other.compose && env(self) == env(other)
    }
}

#[derive(Serialize)]
pub struct EnvFile {
    path: PathBuf,
    /// Missing when the stack has no .env file.
    content: Option<String>,
}

pub enum FileError {
    Access { path: PathBuf, error: io::Error },
    /// The file is in a folder of the host that Cale's container does not have.
    NotMounted { path: PathBuf, folder: PathBuf },
    /// The file is not the one the edit was based on.
    Changed,
    /// The path is not one of the compose files of the stack.
    Unknown,
}

/// Opposite of the comma separated lists `StackFiles::new` takes.
pub fn join_paths(paths: &[PathBuf]) -> String {
    let paths: Vec<_> = paths.iter().map(|path| path.to_string_lossy()).collect();
    paths.join(",")
}

impl StackFiles {
    /// Takes comma separated lists of files, like in the labels set by Compose.
    pub fn new(working_dir: &str, config_files: &str, env_files: &str) -> Self {
        let working_dir = PathBuf::from(working_dir);
        let paths = |list: &str| {
            list.split(',')
                .filter(|path| !path.is_empty())
                .map(|path| working_dir.join(path))
                .collect()
        };
        Self {
            config_files: paths(config_files),
            env_files: paths(env_files),
            working_dir,
        }
    }

    /// Writes the files of a new stack in its own folder. Fails if the folder exists.
    pub async fn create(
        stacks_dir: &Path,
        name: &str,
        compose: String,
        env: Option<String>,
    ) -> Result<Self, FileError> {
        let stacks_dir = stacks_dir.to_owned();
        let working_dir = stacks_dir.join(name);
        blocking(move || {
            let files = Self {
                config_files: vec![working_dir.join("compose.yaml")],
                env_files: Vec::new(),
                working_dir,
            };
            match files.write_new(&stacks_dir, &compose, env.as_deref()) {
                Ok(()) => Ok(files),
                Err(error) => Err(FileError::Access {
                    path: files.working_dir,
                    error,
                }),
            }
        })
        .await
    }

    fn write_new(&self, stacks_dir: &Path, compose: &str, env: Option<&str>) -> io::Result<()> {
        let folder = &self.working_dir;
        fs::create_dir_all(stacks_dir)?;
        fs::create_dir(folder)?;
        copy_owner(stacks_dir, folder)?;

        let write = || -> io::Result<()> {
            for path in &self.config_files {
                create_file(path, folder, compose, 0o644)?;
            }
            if let Some(env) = env {
                create_file(&folder.join(".env"), folder, env, ENV_MODE)?;
            }
            Ok(())
        };
        // The folder was just created, so there is nothing else to lose in it.
        write().inspect_err(|_| {
            let _ = fs::remove_dir_all(folder);
        })
    }

    pub async fn read_compose(self) -> Result<Vec<TextFile>, FileError> {
        blocking(move || read_all(self.config_files)).await
    }

    pub async fn snapshot(self) -> Result<Snapshot, FileError> {
        let env_path = self.main_env_path();
        blocking(move || {
            let compose = read_all(self.config_files)?;
            let env = if self.env_files.is_empty() {
                let EnvFile { path, content } = read_env(env_path)?;
                content
                    .map(|content| TextFile { path, content })
                    .into_iter()
                    .collect()
            } else {
                read_all(self.env_files)?
            };
            Ok(Snapshot { compose, env })
        })
        .await
    }

    /// Whether the snapshot was taken from the files this stack uses now.
    pub fn matches(&self, snapshot: &Snapshot) -> bool {
        let env_paths = self.env_paths();
        snapshot.compose.iter().map(|f| &f.path).eq(&self.config_files)
            && snapshot.env.iter().all(|f| env_paths.contains(&f.path))
    }

    /// Puts the files back as they were. The snapshot has to match this stack.
    pub async fn restore(self, snapshot: Snapshot) -> Result<(), FileError> {
        blocking(move || {
            for TextFile { path, content } in snapshot.compose {
                fs::write(&path, content).map_err(|error| FileError::Access { path, error })?;
            }
            for path in self.env_paths() {
                let saved = snapshot.env.iter().find(|file| file.path == path);
                let content = saved.map(|file| file.content.as_str());
                let result = match (content, path.exists()) {
                    (Some(content), false) => {
                        create_file(&path, &self.working_dir, content, ENV_MODE)
                    }
                    // Emptied rather than deleted when there was no file.
                    (content, true) => fs::write(&path, content.unwrap_or_default()),
                    (None, false) => Ok(()),
                };
                result.map_err(|error| FileError::Access { path, error })?;
            }
            Ok(())
        })
        .await
    }

    fn env_paths(&self) -> Vec<PathBuf> {
        if self.env_files.is_empty() {
            vec![self.working_dir.join(".env")]
        } else {
            self.env_files.clone()
        }
    }

    /// The env file to edit. Compose ignores `.env` when it is given other files, and
    /// the last one wins.
    fn main_env_path(&self) -> PathBuf {
        let default = self.working_dir.join(".env");
        match self.env_files.last() {
            Some(last) if !self.env_files.contains(&default) => last.clone(),
            _ => default,
        }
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
        blocking(move || read_env(self.main_env_path())).await
    }

    /// `previous` is the content the edit started from, `None` when there was no file.
    pub async fn write_env(
        self,
        content: String,
        previous: Option<String>,
    ) -> Result<(), FileError> {
        blocking(move || {
            let current = read_env(self.main_env_path())?;
            if current.content != previous {
                return Err(FileError::Changed);
            }

            let path = current.path;
            let result = if previous.is_some() {
                // Written in place, which keeps the owner and the permissions of the file.
                fs::write(&path, content)
            } else {
                let folder = path.parent().unwrap_or(&self.working_dir);
                create_file(&path, folder, &content, ENV_MODE)
            };
            result.map_err(|error| FileError::Access { path, error })
        })
        .await
    }
}

fn read_all(paths: Vec<PathBuf>) -> Result<Vec<TextFile>, FileError> {
    paths
        .into_iter()
        .map(|path| match read_text(&path) {
            Ok(content) => Ok(TextFile { path, content }),
            Err(error) => Err(FileError::Access { path, error }),
        })
        .collect()
}

fn read_env(path: PathBuf) -> Result<EnvFile, FileError> {
    // Without this, a folder that is not mounted looks like a stack without a .env file.
    if let Some(folder) = path.parent()
        && let Err(error) = fs::read_dir(folder)
    {
        let path = folder.to_owned();
        return Err(FileError::Access { path, error });
    }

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

fn create_file(path: &Path, folder: &Path, content: &str, mode: u32) -> io::Result<()> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(mode)
        .open(path)?;
    file.write_all(content.as_bytes())?;
    copy_owner(folder, path)
}

/// Cale often runs as root in its container, this hands new files over to whoever
/// owns the folder they are in.
fn copy_owner(folder: &Path, path: &Path) -> io::Result<()> {
    let owner = fs::metadata(folder)?;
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
