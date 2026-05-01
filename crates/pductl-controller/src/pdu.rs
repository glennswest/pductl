//! Reconciler for the `Pdu` CRD. Each pass: resolve credentials, probe the
//! device, snapshot outlet states, optionally drive `spec.outlets[*].
//! desiredState`, and write the result into `.status`.

use std::sync::Arc;
use std::time::Duration;

use anyhow::Context;
use chrono::Utc;
use futures::StreamExt;
use kube::{
    Api, Client, ResourceExt,
    api::{Patch, PatchParams},
    runtime::controller::{Action, Controller},
};
use pductl_api::{Pdu, PduStatus, PowerState};
use pductl_driver::{Credentials, DriverError, PduDriver, build_driver};
use serde_json::json;
use tracing::{error, info, warn};

use crate::{Context_, secrets};

const FIELD_MANAGER: &str = "pductl-controller";
const DEFAULT_REQUEUE: Duration = Duration::from_secs(30);
const ERROR_REQUEUE: Duration = Duration::from_secs(15);

pub async fn run(ctx: Arc<Context_>) -> anyhow::Result<()> {
    let api: Api<Pdu> = match &ctx.namespace {
        Some(ns) => Api::namespaced(ctx.client.clone(), ns),
        None => Api::all(ctx.client.clone()),
    };

    Controller::new(api, Default::default())
        .run(reconcile, on_error, ctx.clone())
        .for_each(|res| async move {
            match res {
                Ok((obj, _)) => info!(name = %obj.name, ns = ?obj.namespace, "Pdu reconciled"),
                Err(e) => warn!(error = %e, "Pdu reconcile error"),
            }
        })
        .await;

    Ok(())
}

async fn reconcile(obj: Arc<Pdu>, ctx: Arc<Context_>) -> Result<Action, ReconcileError> {
    let ns = obj.namespace().ok_or(ReconcileError::MissingNamespace)?;
    let name = obj.name_any();

    let creds = secrets::resolve(&ctx.client, &ns, &obj.spec)
        .await
        .map_err(ReconcileError::CredentialResolve)?;

    match reconcile_inner(&obj, &ns, &name, creds, &ctx.client).await {
        Ok(status) => {
            patch_status(&ctx.client, &ns, &name, status).await?;
            Ok(Action::requeue(requeue_for(&obj)))
        }
        Err(e) => {
            let status = PduStatus {
                reachable: false,
                last_error: Some(e.to_string()),
                last_observed_at: Some(Utc::now().to_rfc3339()),
                ..Default::default()
            };
            patch_status(&ctx.client, &ns, &name, status).await?;
            error!(%name, ns=%ns, error=%e, "Pdu reconcile failed");
            Ok(Action::requeue(ERROR_REQUEUE))
        }
    }
}

async fn reconcile_inner(
    obj: &Pdu,
    _ns: &str,
    name: &str,
    creds: Credentials,
    _client: &Client,
) -> Result<PduStatus, DriverError> {
    let driver = build_driver(&obj.spec, creds)?;
    let info = driver.probe().await?;

    // Apply per-outlet desired states declared on the Pdu itself. Members of
    // a PowerGroup are driven separately by the PowerGroup reconciler.
    for outlet in &obj.spec.outlets {
        if let Some(desired) = outlet.desired_state {
            apply_if_drift(&*driver, outlet.index, desired).await?;
        }
    }

    let outlets = driver.read_outlets().await?;

    info!(
        %name,
        model = ?info.model,
        firmware = ?info.firmware,
        outlets = outlets.len(),
        "probed PDU"
    );

    Ok(PduStatus {
        reachable: true,
        model: info.model,
        firmware: info.firmware,
        outlets,
        last_observed_at: Some(Utc::now().to_rfc3339()),
        last_error: None,
    })
}

/// Read once, only issue a SET if the outlet is not already in the desired
/// state. Cycle is always issued — it has no idempotent equivalent.
async fn apply_if_drift(
    driver: &dyn PduDriver,
    index: u32,
    desired: PowerState,
) -> Result<(), DriverError> {
    if matches!(desired, PowerState::Cycle) {
        return driver.set_outlet(index, desired).await;
    }
    let snapshot = driver.read_outlets().await?;
    if let Some(o) = snapshot.iter().find(|o| o.index == index) {
        if o.state == desired {
            return Ok(());
        }
    }
    driver.set_outlet(index, desired).await
}

async fn patch_status(
    client: &Client,
    ns: &str,
    name: &str,
    status: PduStatus,
) -> Result<(), ReconcileError> {
    let api: Api<Pdu> = Api::namespaced(client.clone(), ns);
    let patch = json!({ "status": status });
    api.patch_status(name, &PatchParams::apply(FIELD_MANAGER).force(), &Patch::Apply(&patch))
        .await
        .context("patch Pdu status")
        .map_err(ReconcileError::StatusUpdate)?;
    Ok(())
}

fn requeue_for(obj: &Pdu) -> Duration {
    obj.spec
        .poll_interval
        .as_deref()
        .and_then(|s| humantime::parse_duration(s).ok())
        .unwrap_or(DEFAULT_REQUEUE)
}

fn on_error(_obj: Arc<Pdu>, _err: &ReconcileError, _ctx: Arc<Context_>) -> Action {
    Action::requeue(ERROR_REQUEUE)
}

#[derive(Debug, thiserror::Error)]
pub enum ReconcileError {
    #[error("Pdu has no namespace")]
    MissingNamespace,

    #[error("driver: {0}")]
    Driver(#[from] DriverError),

    #[error("resolve credentials: {0}")]
    CredentialResolve(anyhow::Error),

    #[error("update status: {0}")]
    StatusUpdate(anyhow::Error),
}
