mod service;

use std::path::PathBuf;

use clap::{Parser, Subcommand};
use tokio::sync::watch;
use tracing_subscriber::EnvFilter;

use crate::service::{pair_device, print_status, revoke_device, run_daemon, AgentConfig};

#[derive(Debug, Parser)]
#[command(name = "devmesh-agent", version, about = "DevMesh headless Client Agent daemon & CLI")]
struct Cli {
    /// Local data directory for SQLite DB and encrypted keystore fallback.
    #[arg(long, env = "DEVMESH_DATA_DIR")]
    data_dir: Option<PathBuf>,

    /// Control Plane base URL.
    #[arg(long, env = "DEVMESH_CONTROL_PLANE_URL", default_value = "http://127.0.0.1:8000")]
    control_plane_url: String,

    /// Human-readable device name.
    #[arg(long, env = "DEVMESH_DEVICE_NAME")]
    device_name: Option<String>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Start the background DevMesh Client Agent daemon (WSS + mDNS + heartbeats).
    Start {
        /// User/device bearer token for Control Plane authentication.
        #[arg(long, env = "DEVMESH_TOKEN", default_value = "")]
        token: String,

        /// Local QUIC UDP port advertised via mDNS.
        #[arg(long, default_value_t = 47820)]
        quic_port: u16,

        /// Heartbeat interval in seconds.
        #[arg(long, default_value_t = 15)]
        heartbeat_secs: u64,
    },
    /// Initiate a new 180s pairing code or claim an existing code.
    Pair {
        /// User bearer token for Control Plane REST API.
        #[arg(long, env = "DEVMESH_TOKEN")]
        token: String,

        /// Optional pairing code to claim. Omit to initiate a new pairing session.
        #[arg(long)]
        code: Option<String>,
    },
    /// Show local device identity, system resources, and paired peers.
    Status,
    /// Revoke a paired device by UUID.
    Revoke {
        /// User bearer token for Control Plane REST API.
        #[arg(long, env = "DEVMESH_TOKEN")]
        token: String,

        /// Target device UUID to revoke.
        device_id: String,
    },
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env().add_directive("info".parse()?))
        .init();

    let cli = Cli::parse();
    let mut cfg = AgentConfig::default();
    if let Some(dir) = cli.data_dir {
        cfg.data_dir = dir;
    }
    cfg.control_plane_url = cli.control_plane_url;
    if let Some(name) = cli.device_name {
        cfg.device_name = name;
    }

    match cli.command {
        Commands::Start {
            token,
            quic_port,
            heartbeat_secs,
        } => {
            cfg.quic_port = quic_port;
            cfg.heartbeat_interval_secs = heartbeat_secs;
            let (shutdown_tx, shutdown_rx) = watch::channel(false);

            tokio::spawn(async move {
                let _ = tokio::signal::ctrl_c().await;
                let _ = shutdown_tx.send(true);
            });

            run_daemon(cfg, token, shutdown_rx).await?;
        }
        Commands::Pair { token, code } => {
            pair_device(&cfg, &token, code).await?;
        }
        Commands::Status => {
            print_status(&cfg).await?;
        }
        Commands::Revoke { token, device_id } => {
            revoke_device(&cfg, &token, &device_id).await?;
        }
    }

    Ok(())
}
