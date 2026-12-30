//! Finds the files of stacks deployed from another container, such as Arcane or Portainer.
//!
//! Compose records their paths as that container sees them. When one of Cale's own mounts
//! leads to the same files, the recorded path becomes a link to them. Using the real path
//! instead would change what `./data` means, and containers would start with empty folders.

use std::{
    fs, io,
    os::unix::fs::symlink,
    path::{Component, Path, PathBuf},
};

use tokio::task::spawn_blocking;

use crate::{
    docker::{self, Mount},
    stack_files::{FileError, StackFiles},
};

/// Makes the files of a stack available at their recorded paths, when possible.
/// Only fails when it knows which folder is missing, reading the files tells the rest.
pub async fn reach(files: &StackFiles, data_dir: &Path) -> Result<(), FileError> {
    for path in files.config_files.iter().chain(&files.env_files) {
        let checked = path.clone();
        let exists = spawn_blocking(move || checked.exists());
        if is_plain(path) && !exists.await.expect("file task panicked") {
            reach_file(path, data_dir).await?;
        }
    }
    Ok(())
}

async fn reach_file(path: &Path, data_dir: &Path) -> Result<(), FileError> {
    let containers = match docker::container_mounts().await {
        Ok(containers) => containers,
        Err(error) => {
            tracing::warn!("could not look for {}: {error}", path.display());
            return Ok(());
        }
    };
    // Outside of a container, Cale already sees the paths of the host.
    let Some(own) = containers.iter().find(|container| container.is_cale) else {
        return Ok(());
    };

    let mut origins: Vec<(PathBuf, &Mount)> = Vec::new();
    for container in containers.iter().filter(|container| !container.is_cale) {
        let Some(mount) = deepest(&container.mounts, path, |mount| &mount.destination) else {
            continue;
        };
        let Some(host_path) = rebase(path, &mount.destination, &mount.source) else {
            continue;
        };
        let known = origins.iter().any(|(known, _)| *known == host_path);
        if !known && docker::has_path(&container.id, path).await {
            origins.push((host_path, mount));
        }
    }
    if origins.len() > 1 {
        // Editing the files of another stack would be worse than not finding them.
        tracing::warn!("{} exists in several containers", path.display());
        return Ok(());
    }
    let origin = origins.pop();

    // Otherwise the stack was deployed from the host itself.
    let (host_path, seen_from) = match &origin {
        Some((host_path, mount)) => (host_path.as_path(), mount.destination.as_path()),
        None => (path, Path::new("/")),
    };
    let Some(mount) = deepest(&own.mounts, host_path, |mount| &mount.source) else {
        return match &origin {
            Some((host_path, mount)) => Err(FileError::NotMounted {
                path: path.to_owned(),
                folder: folder_to_mount(host_path, mount),
            }),
            None => Ok(()),
        };
    };
    let Some(here) = rebase(host_path, &mount.source, &mount.destination) else {
        return Ok(());
    };

    let shared = depth(path, seen_from).min(depth(host_path, &mount.source));
    let folders = shared_folders(path, &here, shared);
    let own_mounts: Vec<PathBuf> = own.mounts.iter().map(|m| m.destination.clone()).collect();
    let data_dir = data_dir.to_owned();
    let linked = spawn_blocking(move || {
        if here.is_file() {
            link(&folders, &own_mounts, &data_dir)
        } else {
            Ok(())
        }
    });
    if let Err(error) = linked.await.expect("file task panicked") {
        tracing::warn!("could not link {}: {error}", path.display());
    }
    Ok(())
}

/// Links the first folder that is missing, so files next to it are found too.
fn link(folders: &[(PathBuf, PathBuf)], own_mounts: &[PathBuf], data_dir: &Path) -> io::Result<()> {
    for (folder, target) in folders {
        if folder.exists() {
            continue;
        }
        let Some(parent) = folder.parent() else {
            continue;
        };
        if !is_private(parent, own_mounts, data_dir)? {
            return Ok(());
        }
        // Links in the data directory outlive the container, their target may be gone.
        if folder.is_symlink() {
            fs::remove_file(folder)?;
        }
        fs::create_dir_all(parent)?;
        return match symlink(target, folder) {
            // Another request was faster.
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Ok(()),
            result => result,
        };
    }
    Ok(())
}

/// Whether only Cale sees this folder. Links must never be written in folders of the host.
fn is_private(folder: &Path, own_mounts: &[PathBuf], data_dir: &Path) -> io::Result<bool> {
    let Some(existing) = folder.ancestors().find(|ancestor| ancestor.exists()) else {
        return Ok(false);
    };
    let mounted = own_mounts
        .iter()
        .any(|mount| mount != data_dir && existing.starts_with(mount));
    Ok(!mounted && existing.canonicalize()? == existing)
}

/// Folders that hold the file on both sides, outermost first.
fn shared_folders(path: &Path, here: &Path, shared: usize) -> Vec<(PathBuf, PathBuf)> {
    let mut folders: Vec<_> = path
        .ancestors()
        .zip(here.ancestors())
        .skip(1)
        .take(shared)
        .map(|(folder, target)| (folder.to_owned(), target.to_owned()))
        .collect();
    folders.reverse();
    folders
}

fn folder_to_mount(host_path: &Path, mount: &Mount) -> PathBuf {
    // Neither the whole disk nor a single file.
    if mount.source == Path::new("/") || mount.source == host_path {
        host_path.parent().unwrap_or(host_path).to_owned()
    } else {
        mount.source.clone()
    }
}

/// The mount that provides this path: the closest one hides the others.
fn deepest<'a>(
    mounts: &'a [Mount],
    path: &Path,
    side: impl Fn(&Mount) -> &PathBuf,
) -> Option<&'a Mount> {
    mounts
        .iter()
        .filter(|mount| path.starts_with(side(mount)))
        .max_by_key(|mount| side(mount).components().count())
}

fn rebase(path: &Path, from: &Path, to: &Path) -> Option<PathBuf> {
    let rest = path.strip_prefix(from).ok()?;
    // Joining an empty path would add a slash at the end.
    Some(if rest.as_os_str().is_empty() {
        to.to_owned()
    } else {
        to.join(rest)
    })
}

/// How many levels a path is below a folder.
fn depth(path: &Path, folder: &Path) -> usize {
    path.strip_prefix(folder)
        .map_or(0, |rest| rest.components().count())
}

/// These paths come from labels, so they may be anything.
fn is_plain(path: &Path) -> bool {
    path.is_absolute()
        && path
            .components()
            .all(|part| matches!(part, Component::RootDir | Component::Normal(_)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mount(source: &str, destination: &str) -> Mount {
        Mount {
            source: source.into(),
            destination: destination.into(),
        }
    }

    #[test]
    fn the_closest_mount_wins() {
        let mounts = [
            mount("/volumes/arcane", "/app/data"),
            mount("/srv/projects", "/app/data/projects"),
            mount("/volumes/other", "/app/database"),
        ];
        let found = deepest(
            &mounts,
            Path::new("/app/data/projects/blog/compose.yaml"),
            |mount| &mount.destination,
        );
        assert_eq!(found.unwrap().source, Path::new("/srv/projects"));
    }

    #[test]
    fn paths_keep_their_end_when_moved() {
        let moved = |path: &str| rebase(Path::new(path), Path::new("/data"), Path::new("/srv"));

        assert_eq!(moved("/data/blog"), Some("/srv/blog".into()));
        assert_eq!(moved("/data").unwrap().as_os_str(), "/srv");
        assert_eq!(moved("/database"), None);
    }

    #[test]
    fn folders_are_paired_from_the_outermost() {
        let folders = shared_folders(
            Path::new("/data/compose/3/compose.yml"),
            Path::new("/volumes/portainer/compose/3/compose.yml"),
            3,
        );
        let expected: Vec<(PathBuf, PathBuf)> = vec![
            ("/data".into(), "/volumes/portainer".into()),
            ("/data/compose".into(), "/volumes/portainer/compose".into()),
            ("/data/compose/3".into(), "/volumes/portainer/compose/3".into()),
        ];
        assert_eq!(folders, expected);
    }

    #[test]
    fn never_suggests_to_mount_the_whole_disk() {
        let host_path = Path::new("/home/me/blog/compose.yaml");
        assert_eq!(
            folder_to_mount(host_path, &mount("/", "/host")),
            Path::new("/home/me/blog")
        );
        assert_eq!(
            folder_to_mount(host_path, &mount("/home/me", "/stacks")),
            Path::new("/home/me")
        );
    }
}
