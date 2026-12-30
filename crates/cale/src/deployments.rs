//! Redeploys stacks with the Compose CLI, and remembers the last run of each one.

use std::{
    collections::HashMap,
    env, io,
    process::Stdio,
    sync::{Arc, Mutex, MutexGuard},
};

use serde::Serialize;
use tokio::{
    io::{AsyncBufReadExt, AsyncRead, BufReader},
    process::Command,
};

use crate::stack_files::StackFiles;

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

#[derive(Clone, Serialize)]
pub struct Deployment {
    status: Status,
    log: String,
}

#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Status {
    Running,
    Succeeded,
    Failed,
}

/// Last deployment of each stack, lost when Cale restarts.
#[derive(Clone, Default)]
pub struct Deployments(Arc<Mutex<HashMap<String, Deployment>>>);

impl Deployments {
    pub fn latest(&self, stack: &str) -> Option<Deployment> {
        self.lock().get(stack).cloned()
    }

    /// Runs in the background, so it goes on when the browser is closed.
    /// Returns `false` when this stack is already being redeployed.
    pub fn start(&self, stack: String, files: StackFiles) -> bool {
        {
            let mut deployments = self.lock();
            if let Some(latest) = deployments.get(&stack)
                && latest.status == Status::Running
            {
                return false;
            }
            let deployment = Deployment {
                status: Status::Running,
                log: String::new(),
            };
            deployments.insert(stack.clone(), deployment);
        }

        let this = self.clone();
        tokio::spawn(async move {
            let status = match this.deploy(&stack, &files).await {
                Ok(true) => Status::Succeeded,
                Ok(false) => Status::Failed,
                Err(error) => {
                    this.log(&stack, &format!("Could not run docker compose: {error}\n"));
                    Status::Failed
                }
            };
            if let Some(deployment) = this.lock().get_mut(&stack) {
                deployment.status = status;
            }
        });
        true
    }

    async fn deploy(&self, stack: &str, files: &StackFiles) -> io::Result<bool> {
        self.log(stack, "Checking the files of the stack\n");
        if !self.compose(stack, files, &["config", "--quiet"]).await? {
            self.log(stack, "These files are not valid, nothing was changed\n");
            return Ok(false);
        }

        self.log(stack, "Applying changes\n");
        // Never add --yes: it also accepts to recreate volumes, which deletes their data.
        self.compose(stack, files, &["up", "--detach"]).await
    }

    /// Returns whether the command succeeded.
    async fn compose(&self, stack: &str, files: &StackFiles, args: &[&str]) -> io::Result<bool> {
        let mut command = Command::new("docker");
        command
            .args(["compose", "--ansi", "never", "--progress", "plain"])
            .args(["--project-name", stack, "--project-directory"])
            .arg(&files.working_dir);
        for path in &files.config_files {
            command.arg("--file").arg(path);
        }
        for path in &files.env_files {
            command.arg("--env-file").arg(path);
        }

        let variables = KEPT_VARIABLES
            .into_iter()
            .filter_map(|name| Some((name, env::var_os(name)?)));
        let mut child = command
            .args(args)
            .env_clear()
            .envs(variables)
            .env("PWD", &files.working_dir)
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
