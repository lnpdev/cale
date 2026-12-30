//! Redeploys, starts, stops and removes stacks with the Compose CLI, and remembers
//! the last run of each one.

use std::{
    collections::HashMap,
    env, io,
    process::Stdio,
    sync::{Arc, Mutex, MutexGuard},
};

use serde::{Deserialize, Serialize};
use tokio::{
    io::{AsyncBufReadExt, AsyncRead, BufReader},
    process::Command,
    task::JoinHandle,
};

use crate::{
    docker::{self, RequestedStops},
    stack_files::StackFiles,
};

/// Only the end of longer logs is kept, in bytes.
const MAX_LOG: usize = 256 * 1024;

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
    /// Pulls the images first, then does the same as `Deploy`.
    Update,
    Start,
    Stop,
    Restart,
    /// Deletes the containers and networks, never the volumes.
    Remove,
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
        action: Action,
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
                action,
                status: Status::Running,
                log: String::new(),
            };
            deployments.insert(stack.clone(), deployment);
        }

        let this = self.clone();
        Some(tokio::spawn(async move {
            let result = match action {
                Action::Deploy => this.deploy(&stack, &files, false).await,
                Action::Update => this.deploy(&stack, &files, true).await,
                Action::Start => this.compose(&stack, None, &["start"]).await,
                Action::Stop => this.stop(&stack, &stops).await,
                Action::Restart => this.compose(&stack, None, &["restart"]).await,
                Action::Remove => this.compose(&stack, None, &["down"]).await,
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
            self.log(stack, "These files are not valid, nothing was changed\n");
            return Ok(false);
        }

        if pull {
            self.log(stack, "Pulling images\n");
            let pull = self.compose(stack, Some(files), &["pull", "--ignore-buildable"]);
            if !pull.await? {
                self.log(stack, "Some images could not be pulled, containers were not changed\n");
                return Ok(false);
            }
        }

        self.log(stack, "Applying changes\n");
        // Never add --yes: it also accepts to recreate volumes, which deletes their data.
        self.compose(stack, Some(files), &["up", "--detach"]).await
    }

    async fn stop(&self, stack: &str, stops: &RequestedStops) -> io::Result<bool> {
        let running = docker::running_containers(stack).await.unwrap_or_default();
        let succeeded = self.compose(stack, None, &["stop"]).await?;
        stops.record(&running).await;
        Ok(succeeded)
    }

    /// Without files, Compose finds the containers by their labels. Stopping a stack
    /// then works even when its files are broken or missing.
    /// Returns whether the command succeeded.
    async fn compose(
        &self,
        stack: &str,
        files: Option<&StackFiles>,
        args: &[&str],
    ) -> io::Result<bool> {
        let mut command = Command::new("docker");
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
        } else {
            // Away from any .env file, which Compose would read.
            command.current_dir("/");
        }

        let variables = KEPT_VARIABLES
            .into_iter()
            .filter_map(|name| Some((name, env::var_os(name)?)));
        command.args(args).env_clear().envs(variables);
        if let Some(files) = files {
            command.env("PWD", &files.working_dir);
        }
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
