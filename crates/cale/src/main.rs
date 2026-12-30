mod server;

use std::net::SocketAddr;

use clap::{Parser, Subcommand};
use tracing_subscriber::EnvFilter;

#[derive(Parser)]
#[command(version, about = "Self-hosted Docker manager")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Run the web interface and API
    Server {
        // Loopback by default: there is no authentication yet.
        /// Address to listen on
        #[arg(long, env = "CALE_LISTEN", default_value = "127.0.0.1:4280")]
        listen: SocketAddr,
    },
    /// Connect this Docker host to a Cale server (not implemented yet)
    Agent,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    match cli.command {
        Command::Server { listen } => server::run(listen).await,
        Command::Agent => anyhow::bail!("agent mode is not implemented yet"),
    }
}
