//! Reads the Docker host this process runs on, and controls its containers.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard},
};

use bollard::{
    Docker,
    errors::Error,
    models::{ContainerSummary, ContainerSummaryStateEnum},
    query_parameters::ListContainersOptionsBuilder,
};
use serde::{Deserialize, Serialize};

use crate::stack_files::StackFiles;

// Docker has no notion of stacks, Compose keeps track of them with these labels.
const PROJECT_LABEL: &str = "com.docker.compose.project";
const SERVICE_LABEL: &str = "com.docker.compose.service";
const CONFIG_FILES_LABEL: &str = "com.docker.compose.project.config_files";
const ENV_FILES_LABEL: &str = "com.docker.compose.project.environment_file";
const WORKING_DIR_LABEL: &str = "com.docker.compose.project.working_dir";

#[derive(Serialize)]
pub struct Listing {
    stacks: Vec<Stack>,
    /// Containers started without Compose.
    standalone: Vec<Container>,
}

#[derive(Serialize)]
struct Stack {
    name: String,
    containers: Vec<Container>,
}

#[derive(Serialize)]
struct Container {
    id: String,
    name: String,
    service: Option<String>,
    /// Path on the Docker host, comma separated when there are several.
    config_files: Option<String>,
    image: String,
    state: State,
    /// Human readable text from Docker, such as "Up 3 hours (healthy)".
    status: String,
    ports: BTreeSet<Port>,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
enum State {
    Running,
    Unhealthy,
    Restarting,
    Paused,
    Stopped,
    Failed,
}

#[derive(PartialEq, Eq, PartialOrd, Ord, Serialize)]
struct Port {
    private: u16,
    /// Missing when the port is exposed but not published on the host.
    public: Option<u16>,
    protocol: String,
}

#[derive(Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ContainerAction {
    Start,
    Stop,
    Restart,
    /// Only works on stopped containers, and keeps their volumes.
    Remove,
}

/// Containers stopped from Cale, with the time they exited. Many apps exit with an
/// error code when asked to stop, this tells them apart from crashes.
#[derive(Clone, Default)]
pub struct RequestedStops(Arc<Mutex<HashMap<String, String>>>);

impl RequestedStops {
    /// To call once the containers are stopped.
    pub async fn record(&self, ids: &[String]) {
        let Ok(docker) = Docker::connect_with_local_defaults() else {
            return;
        };
        for id in ids {
            if let Some(time) = exit_time(&docker, id).await {
                self.lock().insert(id.clone(), time);
            }
        }
    }

    /// The time changes if the container was started again and then crashed.
    async fn explains_exit(&self, docker: &Docker, id: &str) -> bool {
        let recorded = self.lock().get(id).cloned();
        recorded.is_some() && recorded == exit_time(docker, id).await
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<String, String>> {
        self.0.lock().expect("requested stops lock poisoned")
    }
}

async fn exit_time(docker: &Docker, id: &str) -> Option<String> {
    let container = docker.inspect_container(id, None).await.ok()?;
    container.state?.finished_at
}

/// Returns the full id of a container, given its id or its name.
pub async fn container_id(container: &str) -> Result<String, Error> {
    let docker = Docker::connect_with_local_defaults()?;
    let details = docker.inspect_container(container, None).await?;
    Ok(details.id.unwrap_or_default())
}

pub async fn control_container(id: &str, action: ContainerAction) -> Result<(), Error> {
    let docker = Docker::connect_with_local_defaults()?;
    match action {
        ContainerAction::Start => docker.start_container(id, None).await.map(drop),
        ContainerAction::Stop => docker.stop_container(id, None).await.map(drop),
        ContainerAction::Restart => docker.restart_container(id, None).await,
        ContainerAction::Remove => docker.remove_container(id, None).await,
    }
}

pub async fn list_stacks(stops: &RequestedStops) -> Result<Listing, Error> {
    // Connecting fails when the socket is missing, so this is done on each call:
    // Docker can then be started or restarted after Cale.
    let docker = Docker::connect_with_local_defaults()?;
    let options = ListContainersOptionsBuilder::new().all(true).build();

    let mut stacks: BTreeMap<String, Vec<Container>> = BTreeMap::new();
    let mut standalone = Vec::new();
    for summary in docker.list_containers(Some(options)).await? {
        let project = label(&summary, PROJECT_LABEL);
        let mut container = Container::from(summary);
        if container.state == State::Failed && stops.explains_exit(&docker, &container.id).await {
            container.state = State::Stopped;
        }
        match project {
            Some(project) => stacks.entry(project).or_default().push(container),
            None => standalone.push(container),
        }
    }

    let sorted = |mut containers: Vec<Container>| {
        containers.sort_by(|a, b| a.name.cmp(&b.name));
        containers
    };
    Ok(Listing {
        stacks: stacks
            .into_iter()
            .map(|(name, containers)| Stack {
                name,
                containers: sorted(containers),
            })
            .collect(),
        standalone: sorted(standalone),
    })
}

/// `all` includes the stopped ones.
async fn stack_containers(stack: &str, all: bool) -> Result<Vec<ContainerSummary>, Error> {
    let docker = Docker::connect_with_local_defaults()?;
    let filters = HashMap::from([("label", vec![format!("{PROJECT_LABEL}={stack}")])]);
    let options = ListContainersOptionsBuilder::new()
        .all(all)
        .filters(&filters)
        .build();
    docker.list_containers(Some(options)).await
}

/// Returns the ids of the containers of a stack that are not stopped.
pub async fn running_containers(stack: &str) -> Result<Vec<String>, Error> {
    let containers = stack_containers(stack, false).await?;
    Ok(containers.into_iter().filter_map(|c| c.id).collect())
}

/// Returns `None` when no container belongs to this stack.
pub async fn find_stack_files(stack: &str) -> Result<Option<StackFiles>, Error> {
    // After a partial redeploy, the latest container has the up to date paths.
    let containers = stack_containers(stack, true).await?;
    let runs_cale = containers
        .iter()
        .filter_map(|c| c.id.as_deref())
        .any(is_own_container);
    let latest = containers.into_iter().max_by_key(|c| c.created);

    Ok(latest.and_then(|container| {
        let working_dir = PathBuf::from(label(&container, WORKING_DIR_LABEL)?);
        let paths = |list: String| list.split(',').map(|path| working_dir.join(path)).collect();
        let config_files = paths(label(&container, CONFIG_FILES_LABEL)?);
        let env_files = label(&container, ENV_FILES_LABEL)
            .map(paths)
            .unwrap_or_default();
        Some(StackFiles {
            working_dir,
            config_files,
            env_files,
            runs_cale,
        })
    }))
}

/// Whether this Cale runs in the container with this full id.
/// By default, the hostname inside a container is the start of its id.
pub fn is_own_container(id: &str) -> bool {
    let hostname = fs::read_to_string("/etc/hostname").unwrap_or_default();
    let hostname = hostname.trim();
    hostname.len() == 12 && id.starts_with(hostname)
}

impl From<ContainerSummary> for Container {
    fn from(summary: ContainerSummary) -> Self {
        let service = label(&summary, SERVICE_LABEL);
        let config_files = label(&summary, CONFIG_FILES_LABEL);
        let status = summary.status.unwrap_or_default();

        // The same port is listed once for IPv4 and once for IPv6, the set merges them.
        let ports = summary
            .ports
            .unwrap_or_default()
            .into_iter()
            .map(|port| Port {
                private: port.private_port,
                public: port.public_port,
                protocol: port.typ.map(|typ| typ.to_string()).unwrap_or_default(),
            })
            .collect();

        Self {
            id: summary.id.unwrap_or_default(),
            name: container_name(summary.names.unwrap_or_default()),
            service,
            config_files,
            image: summary.image.unwrap_or_default(),
            state: State::new(summary.state, &status),
            status,
            ports,
        }
    }
}

impl State {
    fn new(state: Option<ContainerSummaryStateEnum>, status: &str) -> Self {
        use ContainerSummaryStateEnum as Docker;

        match state {
            Some(Docker::RUNNING) if status.contains("(unhealthy)") => Self::Unhealthy,
            Some(Docker::RUNNING) => Self::Running,
            Some(Docker::RESTARTING) => Self::Restarting,
            Some(Docker::PAUSED) => Self::Paused,
            Some(Docker::DEAD) => Self::Failed,
            // 130, 137 and 143 are what `docker stop` and Ctrl+C usually leave behind.
            Some(Docker::EXITED) => match exit_code(status) {
                Some(0 | 130 | 137 | 143) | None => Self::Stopped,
                Some(_) => Self::Failed,
            },
            _ => Self::Stopped,
        }
    }
}

/// The container list only gives the exit code inside its text: "Exited (1) 2 days ago".
fn exit_code(status: &str) -> Option<i64> {
    let (code, _) = status.strip_prefix("Exited (")?.split_once(')')?;
    code.parse().ok()
}

/// Names start with a slash. Legacy links add names like "/other/alias", which are skipped.
fn container_name(names: Vec<String>) -> String {
    names
        .iter()
        .map(|name| name.trim_start_matches('/'))
        .find(|name| !name.contains('/'))
        .unwrap_or_default()
        .to_owned()
}

fn label(summary: &ContainerSummary, key: &str) -> Option<String> {
    summary.labels.as_ref()?.get(key).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exited_containers_are_failed_only_on_error() {
        let state = |status| State::new(Some(ContainerSummaryStateEnum::EXITED), status);

        assert_eq!(state("Exited (0) 2 days ago"), State::Stopped);
        assert_eq!(state("Exited (143) 5 minutes ago"), State::Stopped);
        assert_eq!(state("Exited (1) 5 seconds ago"), State::Failed);
    }

    #[test]
    fn container_name_ignores_links() {
        let names = vec!["/web/db".to_owned(), "/db".to_owned()];
        assert_eq!(container_name(names), "db");
    }
}
