mod deployments;
mod docker;
mod generate;
mod locate;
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
    /// Give an account a new random password, and log it out everywhere
    ResetPassword {
        username: String,
        /// Directory holding the database
        #[arg(long, env = "CALE_DATA_DIR", default_value = "data")]
        data_dir: PathBuf,
    },
    /// Let a Cale server on another machine manage this Docker host
    Agent {
        /// Address of the server, such as https://cale.example.com
        #[arg(long, env = "CALE_SERVER")]
        server: String,
        /// Given by the server when the machine is added
        #[arg(long, env = "CALE_TOKEN", hide_env_values = true)]
        token: String,
        /// Directory holding the deployment history of this machine
        #[arg(long, env = "CALE_DATA_DIR", default_value = "data")]
        data_dir: PathBuf,
        /// Directory where new stacks are created [default: "stacks" in the data directory]
        #[arg(long, env = "CALE_STACKS_DIR")]
        stacks_dir: Option<PathBuf>,
    },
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
        Command::ResetPassword { username, data_dir } => {
            let password = server::reset_password(&data_dir, &username).await?;
            println!("New password: {password}");
            println!("Log in with it, then change it from your account page.");
            Ok(())
        }
        Command::Agent {
            server,
            token,
            data_dir,
            stacks_dir,
        } => {
            let stacks_dir = stacks_dir.unwrap_or_else(|| data_dir.join("stacks"));
            server::run_agent(&server, &token, &data_dir, &stacks_dir).await
        }
    }
}
