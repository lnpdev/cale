//! Reads the Docker host this process runs on, and controls its containers.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard},
};

use bollard::{
    Docker,
    container::LogOutput,
    errors::Error,
    models::{
        ContainerInspectResponse, ContainerState, ContainerStateStatusEnum, ContainerSummary,
        ContainerSummaryStateEnum, HealthStatusEnum, ImageInspect, NetworkInspect,
    },
    query_parameters::{
        ContainerArchiveInfoOptionsBuilder, InspectImageOptions, ListContainersOptionsBuilder,
        ListVolumesOptionsBuilder, LogsOptionsBuilder, RemoveVolumeOptions,
    },
};
use futures_util::Stream;
use serde::{Deserialize, Serialize};

use crate::stack_files::StackFiles;

// Docker has no notion of stacks, Compose keeps track of them with these labels.
pub const PROJECT_LABEL: &str = "com.docker.compose.project";
const SERVICE_LABEL: &str = "com.docker.compose.service";
/// "True" for containers created by `docker compose run`.
const ONE_OFF_LABEL: &str = "com.docker.compose.oneoff";
const CONFIG_FILES_LABEL: &str = "com.docker.compose.project.config_files";
const ENV_FILES_LABEL: &str = "com.docker.compose.project.environment_file";
const WORKING_DIR_LABEL: &str = "com.docker.compose.project.working_dir";

#[derive(Serialize)]
pub struct Listing {
    pub stacks: Vec<Stack>,
    /// Containers started without Compose.
    standalone: Vec<Container>,
}

#[derive(Serialize)]
pub struct Stack {
    pub name: String,
    containers: Vec<Container>,
    #[serde(skip)]
    pub files: Option<StackFiles>,
}

impl Stack {
    pub fn without_containers(name: String) -> Self {
        Self {
            name,
            containers: Vec::new(),
            files: None,
        }
    }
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

/// Follows the logs of a container until it stops. Each line starts with its time.
/// `since` is a Unix time in seconds, 0 for no limit.
pub fn container_logs(
    id: &str,
    since: i32,
) -> Result<impl Stream<Item = Result<LogOutput, Error>> + use<>, Error> {
    let docker = Docker::connect_with_local_defaults()?;
    let options = LogsOptionsBuilder::new()
        .follow(true)
        .stdout(true)
        .stderr(true)
        .timestamps(true)
        .since(since)
        .tail("1000")
        .build();
    Ok(docker.logs(id, Some(options)))
}

pub async fn list_stacks(stops: &RequestedStops) -> Result<Listing, Error> {
    // Connecting fails when the socket is missing, so this is done on each call:
    // Docker can then be started or restarted after Cale.
    let docker = Docker::connect_with_local_defaults()?;
    let options = ListContainersOptionsBuilder::new().all(true).build();

    let mut stacks: BTreeMap<String, Stack> = BTreeMap::new();
    let mut standalone = Vec::new();
    for summary in docker.list_containers(Some(options)).await? {
        let project = label(&summary, PROJECT_LABEL);
        let files = stack_files(&summary);
        let mut container = Container::from(summary);
        if container.state == State::Failed && stops.explains_exit(&docker, &container.id).await {
            container.state = State::Stopped;
        }
        let Some(project) = project else {
            standalone.push(container);
            continue;
        };
        let stack = stacks
            .entry(project.clone())
            .or_insert_with(|| Stack::without_containers(project));
        stack.containers.push(container);
        // Docker lists the newest containers first, their paths are the up to date ones.
        if stack.files.is_none() {
            stack.files = files;
        }
    }

    let by_name = |a: &Container, b: &Container| a.name.cmp(&b.name);
    standalone.sort_by(by_name);
    for stack in stacks.values_mut() {
        stack.containers.sort_by(by_name);
    }
    Ok(Listing {
        stacks: stacks.into_values().collect(),
        standalone,
    })
}

fn stack_files(container: &ContainerSummary) -> Option<StackFiles> {
    Some(StackFiles::new(
        &label(container, WORKING_DIR_LABEL)?,
        &label(container, CONFIG_FILES_LABEL)?,
        &label(container, ENV_FILES_LABEL).unwrap_or_default(),
    ))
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

/// How a container is doing after a deployment.
#[derive(Debug, PartialEq)]
pub enum Readiness {
    /// Healthy, or finished without an error.
    Ready,
    /// Without a health check, only time tells whether it keeps running.
    Running { started_at: String },
    /// Its health check has not answered yet.
    Starting,
    Restarting,
    /// Will not recover by itself. The text follows the name of the service.
    Broken(String),
}

impl Readiness {
    fn new(state: ContainerState) -> Self {
        use ContainerStateStatusEnum as Docker;

        match state.status {
            Some(Docker::RUNNING) => match state.health.and_then(|health| health.status) {
                Some(HealthStatusEnum::HEALTHY) => Self::Ready,
                Some(HealthStatusEnum::STARTING) => Self::Starting,
                Some(HealthStatusEnum::UNHEALTHY) => Self::Broken("is unhealthy".to_owned()),
                _ => Self::Running {
                    started_at: state.started_at.unwrap_or_default(),
                },
            },
            Some(Docker::RESTARTING) => Self::Restarting,
            Some(Docker::EXITED) => match state.exit_code {
                Some(0) | None => Self::Ready,
                Some(code) => Self::Broken(format!("exited with code {code}")),
            },
            Some(Docker::DEAD) => Self::Broken("is dead".to_owned()),
            _ => Self::Ready,
        }
    }
}

/// Returns the id, service and readiness of the containers of these services.
pub async fn readiness(
    stack: &str,
    services: &[String],
) -> Result<Vec<(String, String, Readiness)>, Error> {
    let docker = Docker::connect_with_local_defaults()?;
    let mut containers = Vec::new();
    for container in stack_containers(stack, true).await? {
        if label(&container, ONE_OFF_LABEL).as_deref() == Some("True") {
            continue;
        }
        let service = label(&container, SERVICE_LABEL).filter(|name| services.contains(name));
        let (Some(service), Some(id)) = (service, container.id) else {
            continue;
        };
        let details = docker.inspect_container(&id, None).await?;
        let readiness = Readiness::new(details.state.unwrap_or_default());
        containers.push((id, service, readiness));
    }
    Ok(containers)
}

/// The exact image used by a service.
#[derive(Serialize, sqlx::FromRow)]
pub struct UsedImage {
    pub service: String,
    /// Name from the compose file, such as "nginx:1-alpine".
    pub image: String,
    pub image_id: String,
    /// Name to pull this exact image again. Missing for images built on the host.
    pub digest: Option<String>,
}

#[derive(Serialize)]
pub struct Volume {
    pub name: String,
    created_at: Option<String>,
}

/// Lists the volumes Compose created for a stack that no container uses, even a stopped
/// one, apart from the `configured` ones: a removed stack still needs those.
pub async fn unused_volumes(stack: &str, configured: &[String]) -> Result<Vec<Volume>, Error> {
    let docker = Docker::connect_with_local_defaults()?;
    let filters = HashMap::from([
        ("dangling", vec!["true".to_owned()]),
        ("label", vec![format!("{PROJECT_LABEL}={stack}")]),
    ]);
    let options = ListVolumesOptionsBuilder::new().filters(&filters).build();
    let volumes = docker.list_volumes(Some(options)).await?.volumes;

    let mut unused: Vec<Volume> = volumes
        .unwrap_or_default()
        .into_iter()
        .filter(|volume| !configured.contains(&volume.name))
        .map(|volume| Volume {
            name: volume.name,
            created_at: volume.created_at,
        })
        .collect();
    unused.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(unused)
}

/// Deletes its data for good. Docker refuses when a container uses it.
pub async fn remove_volume(name: &str) -> Result<(), Error> {
    let docker = Docker::connect_with_local_defaults()?;
    docker.remove_volume(name, None::<RemoveVolumeOptions>).await
}

/// Whether an image is on this host.
pub async fn has_image(id: &str) -> bool {
    let Ok(docker) = Docker::connect_with_local_defaults() else {
        return false;
    };
    docker
        .inspect_image(id, None::<InspectImageOptions>)
        .await
        .is_ok()
}

pub async fn used_images(stack: &str) -> Result<Vec<UsedImage>, Error> {
    let docker = Docker::connect_with_local_defaults()?;
    // A service can have several containers, they share the same image.
    let mut images = BTreeMap::new();
    for container in stack_containers(stack, true).await? {
        let service = label(&container, SERVICE_LABEL);
        let (Some(service), Some(image), Some(image_id)) =
            (service, container.image, container.image_id)
        else {
            continue;
        };
        let details = docker
            .inspect_image(&image_id, None::<InspectImageOptions>)
            .await;
        let digest = details
            .ok()
            .and_then(|details| details.repo_digests)
            .and_then(|digests| digests.into_iter().next());
        let used = UsedImage {
            service: service.clone(),
            image,
            image_id,
            digest,
        };
        images.insert(service, used);
    }
    Ok(images.into_values().collect())
}

/// Returns `None` when no container belongs to this stack.
pub async fn find_stack_files(stack: &str) -> Result<Option<StackFiles>, Error> {
    // After a partial redeploy, the latest container has the up to date paths.
    let containers = stack_containers(stack, true).await?;
    let latest = containers.iter().max_by_key(|c| c.created);
    Ok(latest.and_then(stack_files))
}

/// Everything Docker knows about a stack.
pub struct StackDetails {
    pub services: Vec<ServiceDetails>,
    /// By name.
    pub networks: HashMap<String, NetworkInspect>,
    /// Service of each container, by id.
    pub ids: HashMap<String, String>,
}

pub struct ServiceDetails {
    pub name: String,
    pub replicas: usize,
    /// The newest one when there are several.
    pub container: ContainerInspectResponse,
    /// Missing when it was deleted.
    pub image: Option<ImageInspect>,
}

pub async fn stack_details(stack: &str) -> Result<StackDetails, Error> {
    let docker = Docker::connect_with_local_defaults()?;
    let mut ids = HashMap::new();
    let mut newest: BTreeMap<String, (usize, ContainerSummary)> = BTreeMap::new();
    for container in stack_containers(stack, true).await? {
        if label(&container, ONE_OFF_LABEL).as_deref() == Some("True") {
            continue;
        }
        let (Some(service), Some(id)) = (label(&container, SERVICE_LABEL), &container.id) else {
            continue;
        };
        ids.insert(id.clone(), service.clone());
        match newest.get_mut(&service) {
            Some((replicas, known)) => {
                *replicas += 1;
                if container.created > known.created {
                    *known = container;
                }
            }
            None => {
                newest.insert(service, (1, container));
            }
        }
    }

    let mut services = Vec::new();
    let mut networks = HashMap::new();
    for (name, (replicas, summary)) in newest {
        let id = summary.id.unwrap_or_default();
        let container = docker.inspect_container(&id, None).await?;
        let image = container.image.as_deref().unwrap_or_default();
        let image = docker
            .inspect_image(image, None::<InspectImageOptions>)
            .await
            .ok();

        let settings = container.network_settings.as_ref();
        let used = settings.and_then(|settings| settings.networks.as_ref());
        for network in used.into_iter().flat_map(HashMap::keys) {
            if !networks.contains_key(network)
                && let Ok(details) = docker.inspect_network(network, None).await
            {
                networks.insert(network.clone(), details);
            }
        }
        services.push(ServiceDetails {
            name,
            replicas,
            container,
            image,
        });
    }
    Ok(StackDetails {
        services,
        networks,
        ids,
    })
}

/// A folder of the host, or a volume, that a container sees at another path.
pub struct Mount {
    /// Path on the host, also for volumes.
    pub source: PathBuf,
    pub destination: PathBuf,
}

pub struct ContainerMounts {
    pub id: String,
    /// Whether this Cale runs in it.
    pub is_cale: bool,
    pub mounts: Vec<Mount>,
}

/// Returns the mounts of every container, including the stopped ones.
pub async fn container_mounts() -> Result<Vec<ContainerMounts>, Error> {
    let docker = Docker::connect_with_local_defaults()?;
    let options = ListContainersOptionsBuilder::new().all(true).build();
    let mut containers = Vec::new();
    for id in docker
        .list_containers(Some(options))
        .await?
        .into_iter()
        .filter_map(|container| container.id)
    {
        // It may have been removed since the list was made.
        let Ok(details) = docker.inspect_container(&id, None).await else {
            continue;
        };
        let mounts = details.mounts.unwrap_or_default().into_iter();
        let mounts = mounts
            .filter_map(|mount| {
                Some(Mount {
                    source: mount.source.filter(|source| !source.is_empty())?.into(),
                    destination: mount.destination?.into(),
                })
            })
            .collect();
        containers.push(ContainerMounts {
            is_cale: is_own_container(&id),
            id,
            mounts,
        });
    }
    Ok(containers)
}

/// Whether a path exists inside a container, even a stopped one.
pub async fn has_path(container: &str, path: &Path) -> bool {
    let Ok(docker) = Docker::connect_with_local_defaults() else {
        return false;
    };
    let options = ContainerArchiveInfoOptionsBuilder::default()
        .path(&path.to_string_lossy())
        .build();
    docker
        .get_container_archive_info(container, Some(options))
        .await
        .is_ok()
}

/// A folder of the host given to a service.
pub struct ServiceBind {
    pub service: String,
    pub source: String,
    pub target: String,
}

/// Returns the folders the containers of a stack use now.
pub async fn service_binds(stack: &str) -> Result<Vec<ServiceBind>, Error> {
    let mut binds = Vec::new();
    for container in stack_containers(stack, true).await? {
        let Some(service) = label(&container, SERVICE_LABEL) else {
            continue;
        };
        for mount in container.mounts.unwrap_or_default() {
            if mount.typ.as_deref() == Some("bind")
                && let (Some(source), Some(target)) = (mount.source, mount.destination)
            {
                binds.push(ServiceBind {
                    service: service.clone(),
                    source,
                    target,
                });
            }
        }
    }
    Ok(binds)
}

/// Whether this Cale runs in a container of the stack.
pub async fn runs_cale(stack: &str) -> Result<bool, Error> {
    let running = running_containers(stack).await?;
    Ok(running.iter().any(|id| is_own_container(id)))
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
    fn containers_that_exit_with_an_error_are_broken() {
        let exited = |code| {
            Readiness::new(ContainerState {
                status: Some(ContainerStateStatusEnum::EXITED),
                exit_code: Some(code),
                ..Default::default()
            })
        };

        assert_eq!(exited(0), Readiness::Ready);
        assert_eq!(
            exited(137),
            Readiness::Broken("exited with code 137".to_owned())
        );
    }

    #[test]
    fn container_name_ignores_links() {
        let names = vec!["/web/db".to_owned(), "/db".to_owned()];
        assert_eq!(container_name(names), "db");
    }
}
