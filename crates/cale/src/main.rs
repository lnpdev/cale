mod deployments;
mod docker;
mod server;
mod stack_files;

use std::{net::SocketAddr, path::PathBuf};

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
        /// Address to listen on
        #[arg(long, env = "CALE_LISTEN", default_value = "127.0.0.1:4280")]
        listen: SocketAddr,
        /// Directory holding the database
        #[arg(long, env = "CALE_DATA_DIR", default_value = "data")]
        data_dir: PathBuf,
        /// Directory where new stacks are created [default: "stacks" in the data directory]
        #[arg(long, env = "CALE_STACKS_DIR")]
        stacks_dir: Option<PathBuf>,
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
        Command::Server {
            listen,
            data_dir,
            stacks_dir,
        } => {
            let stacks_dir = stacks_dir.unwrap_or_else(|| data_dir.join("stacks"));
            server::run(listen, &data_dir, &stacks_dir).await
        }
        Command::Agent => anyhow::bail!("agent mode is not implemented yet"),
    }
}
