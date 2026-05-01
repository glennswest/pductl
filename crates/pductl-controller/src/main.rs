use std::sync::Arc;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use kube::{Client, CustomResourceExt};
use tracing::info;
use tracing_subscriber::{fmt, EnvFilter};

mod pdu;
mod powergroup;
mod secrets;

#[derive(Parser, Debug)]
#[command(name = "pductl-controller", version, about = "kube-rs reconciler for power.mkube.io CRDs")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand, Debug)]
enum Cmd {
    /// Run both reconcilers against the current kube context.
    Run {
        /// Watch only this namespace. Default: cluster-wide.
        #[arg(long, env = "PDUCTL_NAMESPACE")]
        namespace: Option<String>,
    },
    /// Print CRD manifests as multi-document YAML to stdout.
    Crds,
}

#[tokio::main]
async fn main() -> Result<()> {
    fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .with_target(false)
        .init();

    match Cli::parse().cmd {
        Cmd::Crds => print_crds(),
        Cmd::Run { namespace } => run(namespace).await,
    }
}

fn print_crds() -> Result<()> {
    use pductl_api::{Pdu, PowerGroup};
    let pdu = serde_yaml::to_string(&Pdu::crd()).context("encode Pdu CRD")?;
    let pg = serde_yaml::to_string(&PowerGroup::crd()).context("encode PowerGroup CRD")?;
    print!("{pdu}---\n{pg}");
    Ok(())
}

async fn run(namespace: Option<String>) -> Result<()> {
    let client = Client::try_default()
        .await
        .context("build kube client from in-cluster or kubeconfig")?;
    info!(?namespace, "starting pductl controller");

    let ctx = Arc::new(Context_ {
        client: client.clone(),
        namespace: namespace.clone(),
    });

    let pdu_task = tokio::spawn(pdu::run(ctx.clone()));
    let pg_task = tokio::spawn(powergroup::run(ctx.clone()));

    tokio::select! {
        r = pdu_task => r.context("pdu reconciler join")??,
        r = pg_task => r.context("powergroup reconciler join")??,
        _ = tokio::signal::ctrl_c() => {
            info!("shutdown requested");
        }
    }
    Ok(())
}

/// Shared context handed to each reconciler. Named with a trailing underscore
/// to avoid colliding with `kube::runtime::controller::Context` in IDE
/// completion.
pub struct Context_ {
    pub client: Client,
    pub namespace: Option<String>,
}
