//! Reconciler for the `PowerGroup` CRD. For each member, look up the
//! referenced `Pdu`, build a driver, drive the member's outlet to
//! `spec.desiredState`, and aggregate per-member status.

use std::collections::HashMap;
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
use pductl_api::{
    MemberStatus, OutletRef, OutletSpec, Pdu, PowerGroup, PowerGroupStatus, PowerState,
};
use pductl_driver::{build_driver, DriverError};
use serde_json::json;
use tokio::time::sleep;
use tracing::{error, info, warn};

use crate::{Context_, secrets};

const FIELD_MANAGER: &str = "pductl-controller";
const DEFAULT_REQUEUE: Duration = Duration::from_secs(30);
const ERROR_REQUEUE: Duration = Duration::from_secs(15);

pub async fn run(ctx: Arc<Context_>) -> anyhow::Result<()> {
    let api: Api<PowerGroup> = match &ctx.namespace {
        Some(ns) => Api::namespaced(ctx.client.clone(), ns),
        None => Api::all(ctx.client.clone()),
    };

    Controller::new(api, Default::default())
        .run(reconcile, on_error, ctx.clone())
        .for_each(|res| async move {
            match res {
                Ok((obj, _)) => info!(name = %obj.name, ns = ?obj.namespace, "PowerGroup reconciled"),
                Err(e) => warn!(error = %e, "PowerGroup reconcile error"),
            }
        })
        .await;

    Ok(())
}

async fn reconcile(obj: Arc<PowerGroup>, ctx: Arc<Context_>) -> Result<Action, ReconcileError> {
    let ns = obj.namespace().ok_or(ReconcileError::MissingNamespace)?;
    let name = obj.name_any();

    let result = drive_members(&obj, &ns, &ctx.client).await;

    let status = match &result {
        Ok(members) => {
            let ready = members
                .iter()
                .filter(|m| m.state == obj.spec.desired_state)
                .count() as u32;
            PowerGroupStatus {
                member_count: obj.spec.members.len() as u32,
                ready_count: ready,
                members: members.clone(),
                last_observed_at: Some(Utc::now().to_rfc3339()),
                last_error: None,
            }
        }
        Err(e) => PowerGroupStatus {
            member_count: obj.spec.members.len() as u32,
            ready_count: 0,
            members: Vec::new(),
            last_observed_at: Some(Utc::now().to_rfc3339()),
            last_error: Some(e.to_string()),
        },
    };

    patch_status(&ctx.client, &ns, &name, status).await?;

    match result {
        Ok(_) => Ok(Action::requeue(DEFAULT_REQUEUE)),
        Err(e) => {
            error!(%name, ns=%ns, error=%e, "PowerGroup reconcile failed");
            Ok(Action::requeue(ERROR_REQUEUE))
        }
    }
}

/// Walk every member in the configured order, drive the outlet to the desired
/// state, then re-read it to populate status.
async fn drive_members(
    obj: &PowerGroup,
    ns: &str,
    client: &Client,
) -> Result<Vec<MemberStatus>, ReconcileError> {
    // Cache one driver per Pdu so a group with many outlets on the same PDU
    // doesn't reopen SNMP sockets per member.
    let mut cache: HashMap<String, (Pdu, Box<dyn pductl_driver::PduDriver>)> = HashMap::new();
    let api: Api<Pdu> = Api::namespaced(client.clone(), ns);

    let order = sequence_order(obj);
    let delay = obj
        .spec
        .sequence
        .as_ref()
        .map(|s| Duration::from_millis(s.delay_ms as u64))
        .unwrap_or_default();

    let mut members_status = Vec::with_capacity(obj.spec.members.len());

    for (i, idx) in order.iter().enumerate() {
        let member = &obj.spec.members[*idx];

        if !cache.contains_key(&member.pdu_ref) {
            let pdu = api
                .get(&member.pdu_ref)
                .await
                .with_context(|| format!("get Pdu {ns}/{}", member.pdu_ref))
                .map_err(ReconcileError::PduFetch)?;
            let creds = secrets::resolve(client, ns, &pdu.spec)
                .await
                .map_err(ReconcileError::CredentialResolve)?;
            let driver = build_driver(&pdu.spec, creds)?;
            cache.insert(member.pdu_ref.clone(), (pdu, driver));
        }
        let (pdu, driver) = cache
            .get(&member.pdu_ref)
            .expect("driver inserted just above");

        let outlet_index = resolve_outlet(&pdu.spec.outlets, &member.outlet)?;

        if i > 0 && !delay.is_zero() {
            sleep(delay).await;
        }

        // Apply if drift, then re-read.
        let snapshot = driver.read_outlets().await?;
        let current = snapshot.iter().find(|o| o.index == outlet_index);
        let needs_set = match (current, obj.spec.desired_state) {
            (_, PowerState::Cycle) => true,
            (Some(o), desired) => o.state != desired,
            (None, _) => true,
        };
        if needs_set {
            driver.set_outlet(outlet_index, obj.spec.desired_state).await?;
        }

        let observed = driver
            .read_outlets()
            .await?
            .into_iter()
            .find(|o| o.index == outlet_index);

        let (state, outlet_name) = match observed {
            Some(o) => (o.state, o.name),
            None => (obj.spec.desired_state, name_for(&pdu.spec.outlets, outlet_index)),
        };

        members_status.push(MemberStatus {
            pdu_ref: member.pdu_ref.clone(),
            outlet_index,
            outlet_name,
            state,
        });
    }

    Ok(members_status)
}

fn resolve_outlet(
    outlets: &[OutletSpec],
    member_outlet: &OutletRef,
) -> Result<u32, ReconcileError> {
    match member_outlet {
        OutletRef::Index(i) => Ok(*i),
        OutletRef::Name(n) => outlets
            .iter()
            .find(|o| o.name.as_deref() == Some(n.as_str()))
            .map(|o| o.index)
            .ok_or_else(|| {
                ReconcileError::Driver(DriverError::UnknownOutlet(format!("name '{n}'")))
            }),
    }
}

fn name_for(outlets: &[OutletSpec], index: u32) -> Option<String> {
    outlets.iter().find(|o| o.index == index).and_then(|o| o.name.clone())
}

/// Resolve `spec.sequence.order` (if any) into actual indices into
/// `spec.members`, falling back to declaration order. Out-of-range entries
/// in `order` are ignored.
fn sequence_order(obj: &PowerGroup) -> Vec<usize> {
    let n = obj.spec.members.len();
    match obj.spec.sequence.as_ref() {
        Some(seq) if !seq.order.is_empty() => seq
            .order
            .iter()
            .filter_map(|i| {
                let i = *i as usize;
                (i < n).then_some(i)
            })
            .collect(),
        _ => (0..n).collect(),
    }
}

async fn patch_status(
    client: &Client,
    ns: &str,
    name: &str,
    status: PowerGroupStatus,
) -> Result<(), ReconcileError> {
    let api: Api<PowerGroup> = Api::namespaced(client.clone(), ns);
    let patch = json!({ "status": status });
    api.patch_status(name, &PatchParams::apply(FIELD_MANAGER).force(), &Patch::Apply(&patch))
        .await
        .context("patch PowerGroup status")
        .map_err(ReconcileError::StatusUpdate)?;
    Ok(())
}

fn on_error(_obj: Arc<PowerGroup>, _err: &ReconcileError, _ctx: Arc<Context_>) -> Action {
    Action::requeue(ERROR_REQUEUE)
}

#[derive(Debug, thiserror::Error)]
pub enum ReconcileError {
    #[error("PowerGroup has no namespace")]
    MissingNamespace,

    #[error("driver: {0}")]
    Driver(#[from] DriverError),

    #[error("fetch referenced Pdu: {0}")]
    PduFetch(anyhow::Error),

    #[error("resolve credentials: {0}")]
    CredentialResolve(anyhow::Error),

    #[error("update status: {0}")]
    StatusUpdate(anyhow::Error),
}

