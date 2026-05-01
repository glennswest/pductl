//! APC AP7932 — 24-outlet Switched Rack PDU. Driven via SNMPv2c against the
//! PowerNet-MIB outlet-control / outlet-status tables.

use std::net::{SocketAddr, ToSocketAddrs};
use std::time::Duration;

use async_trait::async_trait;
use pductl_api::{OutletStatus, PduSpec, PowerState, SnmpVersion};

use super::snmp::{
    self, OutletCommand, OutletState, OID_FIRMWARE, OID_IDENT_NAME, OID_OUTLET_CONTROL,
    OID_OUTLET_COUNT, OID_OUTLET_STATE,
};
use crate::{Credentials, DeviceInfo, DriverError, PduDriver};

const DEFAULT_SNMP_PORT: u16 = 161;
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(5);

/// Driver state. Holds enough configuration to open a fresh SNMP session per
/// call — `csnmp` clients are cheap and avoiding long-lived sockets keeps the
/// reconciler resilient to PDU reboots.
pub struct Ap7932Driver {
    addr: SocketAddr,
    community: String,
    /// Optional override for outlet count. If `None`, the driver queries the
    /// `rPDUOutletDevNumCntrlOutlets` scalar.
    outlet_count_override: Option<u32>,
    /// Optional named outlets so `read_outlets` can echo back human-friendly
    /// names alongside indices.
    outlet_names: Vec<(u32, Option<String>)>,
}

impl Ap7932Driver {
    pub fn from_spec(spec: &PduSpec, creds: Credentials) -> Result<Self, DriverError> {
        let snmp = spec.snmp.as_ref().ok_or_else(|| {
            DriverError::InvalidSpec("apc-ap7932 requires spec.snmp".into())
        })?;
        if !matches!(snmp.version, SnmpVersion::V2c) {
            return Err(DriverError::InvalidSpec(
                "apc-ap7932 currently supports only SNMPv2c".into(),
            ));
        }
        let community = creds.snmp_community.ok_or_else(|| {
            DriverError::MissingCredentials("SNMP community for apc-ap7932".into())
        })?;

        let port = spec.port.unwrap_or(DEFAULT_SNMP_PORT);
        let addr = resolve_addr(&spec.address, port)?;

        let outlet_names = spec
            .outlets
            .iter()
            .map(|o| (o.index, o.name.clone()))
            .collect();

        Ok(Self {
            addr,
            community,
            outlet_count_override: spec.outlet_count,
            outlet_names,
        })
    }

    fn name_for(&self, index: u32) -> Option<String> {
        self.outlet_names
            .iter()
            .find(|(i, _)| *i == index)
            .and_then(|(_, n)| n.clone())
    }

    /// PowerState → PowerNet-MIB outlet command. `Cycle` maps to
    /// `immediateReboot` so the device handles the off→on dwell internally.
    fn command_for(state: PowerState) -> OutletCommand {
        match state {
            PowerState::On => OutletCommand::ImmediateOn,
            PowerState::Off => OutletCommand::ImmediateOff,
            PowerState::Cycle => OutletCommand::ImmediateReboot,
        }
    }
}

#[async_trait]
impl PduDriver for Ap7932Driver {
    fn model_id(&self) -> &'static str {
        "apc-ap7932"
    }

    async fn probe(&self) -> Result<DeviceInfo, DriverError> {
        let client = snmp::connect(self.addr, &self.community, DEFAULT_TIMEOUT).await?;

        let model = snmp::get_string(&client, snmp::oid_exact(OID_IDENT_NAME)?)
            .await
            .ok();
        let firmware = snmp::get_string(&client, snmp::oid_exact(OID_FIRMWARE)?)
            .await
            .ok();
        let outlet_count = match self.outlet_count_override {
            Some(n) => Some(n),
            None => snmp::get_int(&client, snmp::oid_exact(OID_OUTLET_COUNT)?)
                .await
                .ok()
                .and_then(|n| u32::try_from(n).ok()),
        };

        Ok(DeviceInfo {
            model,
            firmware,
            outlet_count,
        })
    }

    async fn read_outlets(&self) -> Result<Vec<OutletStatus>, DriverError> {
        let client = snmp::connect(self.addr, &self.community, DEFAULT_TIMEOUT).await?;

        let count = match self.outlet_count_override {
            Some(n) => n,
            None => {
                let raw = snmp::get_int(&client, snmp::oid_exact(OID_OUTLET_COUNT)?).await?;
                u32::try_from(raw).map_err(|_| {
                    DriverError::Protocol(format!("non-positive outlet count: {raw}"))
                })?
            }
        };

        let mut out = Vec::with_capacity(count as usize);
        for index in 1..=count {
            let oid = snmp::oid_with_suffix(OID_OUTLET_STATE, index)?;
            let raw = snmp::get_int(&client, oid).await?;
            let state = match OutletState::from_i32(raw)? {
                OutletState::On => PowerState::On,
                OutletState::Off => PowerState::Off,
            };
            out.push(OutletStatus {
                index,
                name: self.name_for(index),
                state,
            });
        }
        Ok(out)
    }

    async fn set_outlet(&self, index: u32, state: PowerState) -> Result<(), DriverError> {
        if index == 0 {
            return Err(DriverError::UnknownOutlet(format!(
                "outlet index must be 1-based, got 0"
            )));
        }
        let client = snmp::connect(self.addr, &self.community, DEFAULT_TIMEOUT).await?;
        let oid = snmp::oid_with_suffix(OID_OUTLET_CONTROL, index)?;
        let cmd = Self::command_for(state) as i32;
        snmp::set_int(&client, oid, cmd).await
    }
}

fn resolve_addr(host: &str, port: u16) -> Result<SocketAddr, DriverError> {
    (host, port)
        .to_socket_addrs()
        .map_err(|e| DriverError::Transport(format!("resolve {host}:{port}: {e}")))?
        .next()
        .ok_or_else(|| DriverError::Transport(format!("no addresses for {host}:{port}")))
}
