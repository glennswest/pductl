//! Driver layer: vendor-specific PDU control behind a single async trait.
//!
//! Adding support for a new model is a matter of implementing
//! [`PduDriver`] and registering it in [`build_driver`].

use async_trait::async_trait;
use pductl_api::{OutletStatus, PduSpec, PowerState};
use thiserror::Error;

pub mod apc;

/// Errors a driver can produce. Kept narrow on purpose — controllers map
/// these onto status conditions.
#[derive(Debug, Error)]
pub enum DriverError {
    /// Caller asked for a model the runtime does not know how to handle.
    #[error("unsupported PDU model: {0}")]
    UnsupportedModel(String),

    /// Spec is internally inconsistent for this driver (e.g. SNMP model
    /// without `spec.snmp`).
    #[error("invalid spec: {0}")]
    InvalidSpec(String),

    /// Caller supplied a community/credential reference but the controller
    /// could not resolve it. The controller produces this; drivers receive
    /// already-resolved credentials.
    #[error("missing credentials: {0}")]
    MissingCredentials(String),

    /// Network-level failure talking to the PDU.
    #[error("transport error: {0}")]
    Transport(String),

    /// Device responded but with something we did not expect.
    #[error("protocol error: {0}")]
    Protocol(String),

    /// Outlet referenced by index/name does not exist on this PDU.
    #[error("unknown outlet: {0}")]
    UnknownOutlet(String),
}

/// Resolved credentials for a driver. Kept opaque so callers don't have to
/// know which fields a given driver actually needs.
#[derive(Clone, Debug, Default)]
pub struct Credentials {
    /// SNMPv2c community string (resolved from the Secret referenced in
    /// `spec.snmp.communityRef`).
    pub snmp_community: Option<String>,
}

/// All vendor-specific PDU behavior lives behind this trait.
#[async_trait]
pub trait PduDriver: Send + Sync {
    /// Stable identifier matching `Pdu.spec.model`.
    fn model_id(&self) -> &'static str;

    /// One-shot reachability probe + capability query (model, firmware,
    /// outlet count).
    async fn probe(&self) -> Result<DeviceInfo, DriverError>;

    /// Snapshot of every outlet's current state.
    async fn read_outlets(&self) -> Result<Vec<OutletStatus>, DriverError>;

    /// Drive a single outlet to `state`. Implementations are expected to be
    /// idempotent — issuing `On` to an already-on outlet must succeed.
    async fn set_outlet(&self, index: u32, state: PowerState) -> Result<(), DriverError>;
}

#[derive(Clone, Debug, Default)]
pub struct DeviceInfo {
    pub model: Option<String>,
    pub firmware: Option<String>,
    pub outlet_count: Option<u32>,
}

/// Factory: pick the right driver implementation for `spec.model` and wire it
/// up with the resolved credentials.
pub fn build_driver(
    spec: &PduSpec,
    creds: Credentials,
) -> Result<Box<dyn PduDriver>, DriverError> {
    match spec.model.as_str() {
        "apc-ap7932" => {
            let drv = apc::ap7932::Ap7932Driver::from_spec(spec, creds)?;
            Ok(Box::new(drv))
        }
        other => Err(DriverError::UnsupportedModel(other.to_string())),
    }
}
