//! Agent side: connects to a Cale server and answers its requests about this machine.

use std::time::Duration;

use anyhow::{Context, bail};
use axum::{
    Router,
    http::{
        StatusCode,
        header::{CONNECTION, UPGRADE},
    },
};
use hyper::server::conn::http2::Builder;
use hyper_util::{
    rt::{TokioExecutor, TokioIo, TokioTimer},
    service::TowerToHyperService,
};
use reqwest::{Client, Url};
use tokio::time::{sleep, timeout};

use super::agents::{PING_INTERVAL, PING_TIMEOUT, PROTOCOL, VERSION, VERSION_HEADER};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
const RETRY_DELAY: Duration = Duration::from_secs(5);

/// Connects again each time the connection is lost. Only returns on a bad configuration.
pub async fn run(app: Router, server: &str, token: &str) -> anyhow::Result<()> {
    let url = format!("{}/api/agents/connect", server.trim_end_matches('/'));
    let url = Url::parse(&url).context("the server must be an address such as https://cale.example.com")?;
    if url.scheme() != "https" {
        tracing::warn!("{server} does not use HTTPS, only do this on a network you trust");
    }

    let client = Client::builder().build()?;
    loop {
        match connect(&client, &url, token, app.clone()).await {
            Ok(()) => tracing::warn!("disconnected from {server}"),
            Err(error) => tracing::warn!("no connection to {server}: {error:#}"),
        }
        sleep(RETRY_DELAY).await;
    }
}

/// Returns when the connection closes. Running deployments go on without it.
async fn connect(client: &Client, url: &Url, token: &str, app: Router) -> anyhow::Result<()> {
    let request = client
        .get(url.clone())
        .bearer_auth(token)
        .header(CONNECTION, "upgrade")
        .header(UPGRADE, PROTOCOL)
        .header(VERSION_HEADER, VERSION);
    let response = timeout(CONNECT_TIMEOUT, request.send())
        .await
        .context("the server did not answer in time")??;
    match response.status() {
        StatusCode::SWITCHING_PROTOCOLS => {}
        StatusCode::UNAUTHORIZED => {
            bail!("the token was refused, this machine may have been removed from Cale")
        }
        StatusCode::CONFLICT => bail!("another agent is already connected with this token"),
        status => bail!(
            "unexpected answer {status}, check the address and that the reverse proxy forwards the Upgrade header"
        ),
    }
    let connection = response.upgrade().await?;
    tracing::info!("connected");

    Builder::new(TokioExecutor::new())
        .timer(TokioTimer::new())
        .keep_alive_interval(PING_INTERVAL)
        .keep_alive_timeout(PING_TIMEOUT)
        .serve_connection(TokioIo::new(connection), TowerToHyperService::new(app))
        .await?;
    Ok(())
}
