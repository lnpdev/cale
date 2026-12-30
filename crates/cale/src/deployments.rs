//! Redeploys, starts, stops and removes stacks with the Compose CLI, and remembers
//! the last run of each one.

use std::{
    collections::HashMap,
    env, io,
    path::Path,
    process::Stdio,
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use tokio::{
    io::{AsyncBufReadExt, AsyncRead, BufReader},
    process::Command,
    task::{JoinHandle, spawn_blocking},
    time::{sleep, timeout},
};

use crate::{
    docker::{self, Readiness, RequestedStops, ServiceBind, UsedImage},
    stack_files::{FileError, Snapshot, StackFiles},
};

/// Only the end of longer logs is kept, in bytes.
const MAX_LOG: usize = 256 * 1024;

const CHECK_INTERVAL: Duration = Duration::from_secs(1);
/// A container without a health check has to run this long to count as ready.
const STABLE_AFTER: Duration = Duration::from_secs(10);
/// Leaves time for a few restarts, some apps crash until their database is up.
const MAX_WAIT: Duration = Duration::from_secs(60);
/// Health checks can have a long start period, Docker decides when they fail.
const MAX_HEALTH_WAIT: Duration = Duration::from_secs(5 * 60);
/// For each command of the image cleanup, a slow registry must not block the stack.
const CLEANUP_TIMEOUT: Duration = Duration::from_secs(30);

/// Compose prefers environment variables over the .env file, so the ones of Cale
/// must not reach it, apart from what the CLI needs to find Docker.
const KEPT_VARIABLES: [&str; 6] = [
    "PATH",
    "HOME",
    "XDG_RUNTIME_DIR",
    "DOCKER_HOST",
    "DOCKER_CONTEXT",
    "DOCKER_CONFIG",
];

#[derive(Clone, Copy, PartialEq, Deserialize, Serialize, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(rename_all = "lowercase")]
pub enum Action {
    /// Applies the compose and .env files.
    Deploy,
    /// Pulls the images first, does the same as `Deploy`, then removes the old images.
    Update,
    Start,
    Stop,
    Restart,
    /// Deletes the containers and networks, never the volumes.
    Remove,
    /// Restores the files and images of a past deployment, then applies them.
    Rollback,
    /// Not run on the stack: files kept in the history before a rollback replaces them.
    Save,
}

/// What to do on a stack, with what it needs.
pub enum Operation {
    Deploy { pull: bool },
    Start,
    Stop,
    Restart,
    Remove,
    Rollback(Version),
}

/// What a past deployment used.
pub struct Version {
    pub files: Snapshot,
    pub images: Vec<UsedImage>,
}

impl Operation {
    fn action(&self) -> Action {
        match self {
            Self::Deploy { pull: false } => Action::Deploy,
            Self::Deploy { pull: true } => Action::Update,
            Self::Start => Action::Start,
            Self::Stop => Action::Stop,
            Self::Restart => Action::Restart,
            Self::Remove => Action::Remove,
            Self::Rollback(_) => Action::Rollback,
        }
    }
}

#[derive(Clone, Serialize)]
pub struct Deployment {
    action: Action,
    pub status: Status,
    pub log: String,
}

#[derive(Clone, Copy, PartialEq, Serialize, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(rename_all = "lowercase")]
pub enum Status {
    Running,
    Succeeded,
    Failed,
    /// Cale stopped before the end, only found in the history.
    Interrupted,
}

/// Last deployment of each stack, lost when Cale restarts.
#[derive(Clone, Default)]
pub struct Deployments(Arc<Mutex<HashMap<String, Deployment>>>);

impl Deployments {
    pub fn latest(&self, stack: &str) -> Option<Deployment> {
        self.lock().get(stack).cloned()
    }

    /// Runs in the background, so it goes on when the browser is closed.
    /// Returns a handle on its result, or `None` when an action is already running on
    /// this stack.
    pub fn start(
        &self,
        stack: String,
        operation: Operation,
        files: StackFiles,
        stops: RequestedStops,
    ) -> Option<JoinHandle<Option<Deployment>>> {
        {
            let mut deployments = self.lock();
            if let Some(latest) = deployments.get(&stack)
                && latest.status == Status::Running
            {
                return None;
            }
            let deployment = Deployment {
                action: operation.action(),
                status: Status::Running,
                log: String::new(),
            };
            deployments.insert(stack.clone(), deployment);
        }

        let this = self.clone();
        Some(tokio::spawn(async move {
            let result = match operation {
                Operation::Deploy { pull } => this.deploy(&stack, &files, pull).await,
                Operation::Start => this.compose(&stack, None, &["start"]).await,
                Operation::Stop => this.stop(&stack, &stops).await,
                Operation::Restart => this.compose(&stack, None, &["restart"]).await,
                Operation::Remove => this.compose(&stack, None, &["down"]).await,
                Operation::Rollback(version) => this.rollback(&stack, &files, version).await,
            };
            let status = match result {
                Ok(true) => Status::Succeeded,
                Ok(false) => Status::Failed,
                Err(error) => {
                    this.log(&stack, &format!("Could not run docker compose: {error}\n"));
                    Status::Failed
                }
            };
            this.finish(&stack, status)
        }))
    }

    fn finish(&self, stack: &str, status: Status) -> Option<Deployment> {
        let mut deployments = self.lock();
        let deployment = deployments.get_mut(stack)?;
        deployment.status = status;
        Some(deployment.clone())
    }

    async fn deploy(&self, stack: &str, files: &StackFiles, pull: bool) -> io::Result<bool> {
        self.log(stack, "Checking the files of the stack\n");
        let check = self.compose(stack, Some(files), &["config", "--quiet"]);
        if !check.await? {
            self.log(stack, "These files are not valid, containers were not changed\n");
            return Ok(false);
        }

        match moved_folders(stack, files).await {
            Ok(moved) if moved.is_empty() => {}
            Ok(moved) => {
                for MovedFolder { service, from, to } in moved {
                    self.log(
                        stack,
                        &format!("{service} uses {from}, but would switch to {to} and its data would seem lost\n"),
                    );
                }
                self.log(
                    stack,
                    "Write the full paths used now in the compose file, containers were not changed\n",
                );
                return Ok(false);
            }
            Err(error) => {
                self.log(
                    stack,
                    &format!("Could not check the folders, containers were not changed: {error}\n"),
                );
                return Ok(false);
            }
        }

        let mut old_images = Vec::new();
        if pull {
            // Read before pulling, an image can lose its digest when its tag moves.
            old_images = docker::used_images(stack).await.unwrap_or_default();
            self.log(stack, "Pulling images\n");
            let pull = self.compose(stack, Some(files), &["pull", "--ignore-buildable"]);
            if !pull.await? {
                self.log(stack, "Some images could not be pulled, containers were not changed\n");
                return Ok(false);
            }
        }

        self.log(stack, "Applying changes\n");
        // Never add --yes: it also accepts to recreate volumes, which deletes their data.
        let up = self.compose(stack, Some(files), &["up", "--detach"]);
        if !up.await? {
            return Ok(false);
        }

        self.log(stack, "Waiting for the containers to be ready\n");
        let ready = self.wait_until_ready(stack, files).await?;
        // After a failure they stay, to roll back faster.
        if ready {
            self.remove_old_images(stack, old_images).await;
        }
        Ok(ready)
    }

    /// Only removes images that can be pulled again, a rollback may need them.
    async fn remove_old_images(&self, stack: &str, old_images: Vec<UsedImage>) {
        let Ok(current) = docker::used_images(stack).await else {
            return;
        };
        for UsedImage {
            service,
            image_id,
            digest,
            ..
        } in old_images
        {
            let still_used = current.iter().any(|image| image.image_id == image_id);
            // It may already be gone when several services shared it.
            if still_used || !docker::has_image(&image_id).await {
                continue;
            }

            let can_be_pulled = match digest {
                Some(digest) => succeeds(&["manifest", "inspect", &digest]).await,
                None => false,
            };
            let result = if !can_be_pulled {
                format!("Kept the old image of {service}, it could not be pulled again\n")
            } else if succeeds(&["image", "rm", &image_id]).await {
                format!("Removed the old image of {service}\n")
            } else {
                // Without --force, Docker refuses when a container or another tag uses it.
                format!("Kept the old image of {service}, it is still used elsewhere\n")
            };
            self.log(stack, &result);
        }
    }

    /// Compose only starts the containers, this tells whether they keep running.
    async fn wait_until_ready(&self, stack: &str, files: &StackFiles) -> io::Result<bool> {
        // Containers of services deleted from the files are left out.
        let output = compose_command(stack, Some(files))
            .args(["config", "--services"])
            .stdin(Stdio::null())
            .output()
            .await?;
        if !output.status.success() {
            self.log(stack, &String::from_utf8_lossy(&output.stderr));
            return Ok(false);
        }
        let services: Vec<String> = String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(str::to_owned)
            .collect();

        let begin = Instant::now();
        // When each container was first seen running, with its start time: it changes
        // if the container restarts between two checks.
        let mut running: HashMap<String, (String, Instant)> = HashMap::new();
        loop {
            sleep(CHECK_INTERVAL).await;
            let elapsed = begin.elapsed();
            let containers = match docker::readiness(stack, &services).await {
                Ok(containers) => containers,
                // A container can disappear while it is being read, the next check may work.
                Err(_) if elapsed < MAX_WAIT => continue,
                Err(error) => {
                    self.log(stack, &format!("Could not check the containers: {error}\n"));
                    return Ok(false);
                }
            };

            let mut waiting = false;
            let mut problems = Vec::new();
            for (id, service, readiness) in containers {
                let (max_wait, problem) = match readiness {
                    Readiness::Ready => continue,
                    Readiness::Running { started_at } => {
                        let seen = running
                            .entry(id)
                            .or_insert_with(|| (started_at.clone(), Instant::now()));
                        if seen.0 != started_at {
                            *seen = (started_at, Instant::now());
                        }
                        if seen.1.elapsed() >= STABLE_AFTER {
                            continue;
                        }
                        (MAX_WAIT, "keeps restarting".to_owned())
                    }
                    Readiness::Restarting => (MAX_WAIT, "keeps restarting".to_owned()),
                    Readiness::Starting => {
                        (MAX_HEALTH_WAIT, "did not become healthy in time".to_owned())
                    }
                    Readiness::Broken(problem) => (Duration::ZERO, problem),
                };
                if elapsed < max_wait {
                    waiting = true;
                } else {
                    problems.push(format!("{service} {problem}\n"));
                }
            }

            if !problems.is_empty() {
                self.log(stack, &problems.concat());
                self.log(stack, "The logs of the container may tell why\n");
                return Ok(false);
            }
            if !waiting {
                self.log(stack, "Every container is ready\n");
                return Ok(true);
            }
        }
    }

    async fn rollback(
        &self,
        stack: &str,
        files: &StackFiles,
        version: Version,
    ) -> io::Result<bool> {
        // Everything that can be missing is fetched before anything changes.
        self.log(stack, "Looking for the images of this version\n");
        let mut tags = Vec::new();
        for image in version.images {
            // Names with a digest always mean the same image, Compose handles those.
            if image.image.contains("sha256:") {
                continue;
            }
            let source = if docker::has_image(&image.image_id).await {
                image.image_id
            } else if let Some(digest) = image.digest {
                let mut pull = docker_command();
                pull.args(["pull", &digest]);
                if !self.run(stack, pull).await? {
                    self.log(stack, "This image could not be pulled, nothing was changed\n");
                    return Ok(false);
                }
                digest
            } else {
                let service = image.service;
                self.log(
                    stack,
                    &format!("The image built for {service} was deleted, nothing was changed\n"),
                );
                return Ok(false);
            };
            tags.push((source, image.image));
        }

        self.log(stack, "Restoring the files\n");
        if let Err(error) = files.clone().restore(version.files).await {
            let reason = match error {
                FileError::Access { path, error } => format!("{}: {error}", path.display()),
                FileError::NotMounted { path, .. } => format!("{} is not mounted", path.display()),
                FileError::Changed | FileError::Unknown => "the files have changed".to_owned(),
            };
            self.log(stack, &format!("Could not restore the files, {reason}\n"));
            return Ok(false);
        }

        // Compose then finds the old image under the name used in the files.
        for (source, name) in tags {
            let mut tag = docker_command();
            tag.args(["tag", &source, &name]);
            if !self.run(stack, tag).await? {
                return Ok(false);
            }
        }
        self.deploy(stack, files, false).await
    }

    async fn stop(&self, stack: &str, stops: &RequestedStops) -> io::Result<bool> {
        let running = docker::running_containers(stack).await.unwrap_or_default();
        let succeeded = self.compose(stack, None, &["stop"]).await?;
        stops.record(&running).await;
        Ok(succeeded)
    }

    /// Returns whether the command succeeded.
    async fn compose(
        &self,
        stack: &str,
        files: Option<&StackFiles>,
        args: &[&str],
    ) -> io::Result<bool> {
        let mut command = compose_command(stack, files);
        command.args(args);
        self.run(stack, command).await
    }

    /// Adds the output to the log. Returns whether the command succeeded.
    async fn run(&self, stack: &str, mut command: Command) -> io::Result<bool> {
        let mut child = command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;

        let (stdout, stderr) = (child.stdout.take(), child.stderr.take());
        tokio::join!(self.follow(stack, stdout), self.follow(stack, stderr));
        Ok(child.wait().await?.success())
    }

    async fn follow(&self, stack: &str, output: Option<impl AsyncRead + Unpin>) {
        let Some(output) = output else { return };
        let mut reader = BufReader::new(output);
        let mut line = Vec::new();
        while let Ok(1..) = reader.read_until(b'\n', &mut line).await {
            self.log(stack, &String::from_utf8_lossy(&line));
            line.clear();
        }
    }

    fn log(&self, stack: &str, text: &str) {
        if let Some(deployment) = self.lock().get_mut(stack) {
            let log = &mut deployment.log;
            log.push_str(text);
            if log.len() > MAX_LOG {
                let start = log.ceil_char_boundary(log.len() - MAX_LOG);
                log.drain(..start);
            }
        }
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<String, Deployment>> {
        self.0.lock().expect("deployments lock poisoned")
    }
}

/// The part of `docker compose config` that Cale reads.
#[derive(Deserialize)]
struct Config {
    #[serde(default)]
    services: HashMap<String, ServiceConfig>,
    #[serde(default)]
    volumes: HashMap<String, VolumeConfig>,
}

#[derive(Deserialize)]
struct ServiceConfig {
    #[serde(default)]
    volumes: Vec<ServiceVolume>,
}

#[derive(Deserialize)]
struct ServiceVolume {
    #[serde(rename = "type")]
    kind: String,
    /// Missing for anonymous volumes.
    source: Option<String>,
    #[serde(default)]
    target: String,
}

#[derive(Deserialize)]
struct VolumeConfig {
    /// Full name on the Docker host, such as "blog_database".
    name: String,
}

/// Returns the names of the volumes used by the services of these files, or `None` when
/// the files are not valid.
pub async fn configured_volumes(
    stack: &str,
    files: &StackFiles,
) -> anyhow::Result<Option<Vec<String>>> {
    let config = read_config(stack, files).await?;
    Ok(config.map(|config| {
        let volumes = config.volumes.into_values();
        volumes.map(|volume| volume.name).collect()
    }))
}

struct MovedFolder {
    service: String,
    from: String,
    to: String,
}

/// Some tools give Docker the real path of `./data`, without a trace in the labels. From
/// here, it would become a folder at the recorded path, which is empty on the host.
/// This only happens to stacks found by `locate`.
async fn moved_folders(stack: &str, files: &StackFiles) -> anyhow::Result<Vec<MovedFolder>> {
    let working_dir = files.working_dir.clone();
    let real = spawn_blocking(move || working_dir.canonicalize()).await??;
    if real == files.working_dir {
        return Ok(Vec::new());
    }
    let Some(config) = read_config(stack, files).await? else {
        return Ok(Vec::new());
    };

    let mut moved = Vec::new();
    for ServiceBind {
        service,
        source,
        target,
    } in docker::service_binds(stack).await?
    {
        let configured = config
            .services
            .get(&service)
            .into_iter()
            .flat_map(|config| &config.volumes)
            .find(|volume| volume.kind == "bind" && volume.target == target)
            .and_then(|volume| volume.source.as_ref());
        if let Some(configured) = configured
            && is_moved(&files.working_dir, &source, configured)
        {
            moved.push(MovedFolder {
                service,
                from: source,
                to: configured.clone(),
            });
        }
    }
    Ok(moved)
}

/// Whether both are the same folder of the stack, under different roots.
fn is_moved(working_dir: &Path, current: &str, configured: &str) -> bool {
    let Some(parent) = working_dir.parent() else {
        return false;
    };
    // Starts with the name of the stack's folder, "data" alone could be anything.
    let relative = Path::new(configured).strip_prefix(parent);
    current != configured && relative.is_ok_and(|relative| Path::new(current).ends_with(relative))
}

/// Returns `None` when the files are not valid.
async fn read_config(stack: &str, files: &StackFiles) -> anyhow::Result<Option<Config>> {
    // Without the profiles, optional services and their volumes would be missing.
    let output = compose_command(stack, Some(files))
        .args(["--profile", "*", "config", "--format", "json"])
        .stdin(Stdio::null())
        .output()
        .await?;
    if !output.status.success() {
        return Ok(None);
    }
    Ok(Some(serde_json::from_slice(&output.stdout)?))
}

/// Without files, Compose finds the containers by their labels. Stopping a stack
/// then works even when its files are broken or missing.
fn compose_command(stack: &str, files: Option<&StackFiles>) -> Command {
    let mut command = docker_command();
    command
        .args(["compose", "--ansi", "never", "--progress", "plain"])
        .args(["--project-name", stack]);
    if let Some(files) = files {
        command.arg("--project-directory").arg(&files.working_dir);
        for path in &files.config_files {
            command.arg("--file").arg(path);
        }
        for path in &files.env_files {
            command.arg("--env-file").arg(path);
        }
        command.env("PWD", &files.working_dir);
    } else {
        // Away from any .env file, which Compose would read.
        command.current_dir("/");
    }
    command
}

/// Runs a Docker command without showing its output.
async fn succeeds(args: &[&str]) -> bool {
    let mut command = docker_command();
    command.args(args).stdin(Stdio::null()).kill_on_drop(true);
    let output = timeout(CLEANUP_TIMEOUT, command.output()).await;
    matches!(output, Ok(Ok(output)) if output.status.success())
}

fn docker_command() -> Command {
    let variables = KEPT_VARIABLES
        .into_iter()
        .filter_map(|name| Some((name, env::var_os(name)?)));
    let mut command = Command::new("docker");
    command.env_clear().envs(variables);
    command
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_same_folder_under_another_root_is_moved() {
        let configured = "/app/data/projects/blog/data";
        let moved = |current| is_moved(Path::new("/app/data/projects/blog"), current, configured);

        assert!(moved("/var/lib/docker/volumes/arcane/_data/projects/blog/data"));
        assert!(!moved(configured));
        // Changed on purpose in the compose file.
        assert!(!moved("/srv/data"));
    }
}
