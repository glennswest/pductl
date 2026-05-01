//! Shared SNMPv2c client + PowerNet-MIB helpers for APC PDU drivers.
//!
//! References: APC PowerNet-MIB, enterprises.318. The OIDs used here are the
//! per-outlet control and status tables present on every Switched Rack PDU
//! since at least firmware 3.x.

use std::net::SocketAddr;
use std::time::Duration;

use csnmp::{ObjectIdentifier, ObjectValue, Snmp2cClient};

use crate::DriverError;

/// `.1.3.6.1.4.1.318.1.1.12.3.3.1.1.4` — `rPDUOutletControlOutletCommand`.
/// Suffix the 1-based outlet index to address one outlet.
pub const OID_OUTLET_CONTROL: &[u32] = &[1, 3, 6, 1, 4, 1, 318, 1, 1, 12, 3, 3, 1, 1, 4];

/// `.1.3.6.1.4.1.318.1.1.12.3.5.1.1.4` — `rPDUOutletStatusOutletState`.
pub const OID_OUTLET_STATE: &[u32] = &[1, 3, 6, 1, 4, 1, 318, 1, 1, 12, 3, 5, 1, 1, 4];

/// `.1.3.6.1.4.1.318.1.1.12.1.1` — `rPDUIdentName` (sysName-ish).
pub const OID_IDENT_NAME: &[u32] = &[1, 3, 6, 1, 4, 1, 318, 1, 1, 12, 1, 1, 0];

/// `.1.3.6.1.4.1.318.1.1.12.1.3` — `rPDUIdentFirmwareRev`.
pub const OID_FIRMWARE: &[u32] = &[1, 3, 6, 1, 4, 1, 318, 1, 1, 12, 1, 3, 0];

/// `.1.3.6.1.4.1.318.1.1.12.3.1.1` — `rPDUOutletDevNumCntrlOutlets`.
pub const OID_OUTLET_COUNT: &[u32] = &[1, 3, 6, 1, 4, 1, 318, 1, 1, 12, 3, 1, 1, 0];

/// Outlet-control verb integer encoding from PowerNet-MIB.
#[repr(i32)]
#[derive(Clone, Copy, Debug)]
pub enum OutletCommand {
    ImmediateOn = 1,
    ImmediateOff = 2,
    ImmediateReboot = 3,
}

/// Outlet-state integer encoding from PowerNet-MIB.
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutletState {
    On = 1,
    Off = 2,
}

impl OutletState {
    pub fn from_i32(v: i32) -> Result<Self, DriverError> {
        match v {
            1 => Ok(Self::On),
            2 => Ok(Self::Off),
            other => Err(DriverError::Protocol(format!(
                "unknown outlet state value: {other}"
            ))),
        }
    }
}

/// Build an `ObjectIdentifier` by appending `suffix` to a fixed prefix.
pub fn oid_with_suffix(prefix: &[u32], suffix: u32) -> Result<ObjectIdentifier, DriverError> {
    let mut buf = Vec::with_capacity(prefix.len() + 1);
    buf.extend_from_slice(prefix);
    buf.push(suffix);
    ObjectIdentifier::try_from(buf.as_slice())
        .map_err(|e| DriverError::Protocol(format!("invalid OID: {e}")))
}

pub fn oid_exact(parts: &[u32]) -> Result<ObjectIdentifier, DriverError> {
    ObjectIdentifier::try_from(parts).map_err(|e| DriverError::Protocol(format!("invalid OID: {e}")))
}

/// Open an SNMPv2c session against `addr` with `community`.
pub async fn connect(
    addr: SocketAddr,
    community: &str,
    timeout: Duration,
) -> Result<Snmp2cClient, DriverError> {
    Snmp2cClient::new(
        addr,
        community.as_bytes().to_vec(),
        None,
        Some(timeout),
        Some(2),
    )
    .await
    .map_err(|e| DriverError::Transport(format!("SNMP connect to {addr}: {e}")))
}

/// Fetch a single OID and require an integer-valued response.
pub async fn get_int(client: &Snmp2cClient, oid: ObjectIdentifier) -> Result<i32, DriverError> {
    let v = client
        .get(oid)
        .await
        .map_err(|e| DriverError::Transport(format!("SNMP get {oid}: {e}")))?;
    match v {
        ObjectValue::Integer(i) => Ok(i),
        other => Err(DriverError::Protocol(format!(
            "expected integer at {oid}, got {other:?}"
        ))),
    }
}

/// Fetch a single OID as a UTF-8 string. APC string-valued OIDs are encoded
/// as `OctetString`; we lossily decode for human-readable status fields.
pub async fn get_string(
    client: &Snmp2cClient,
    oid: ObjectIdentifier,
) -> Result<String, DriverError> {
    let v = client
        .get(oid)
        .await
        .map_err(|e| DriverError::Transport(format!("SNMP get {oid}: {e}")))?;
    match v {
        ObjectValue::String(bytes) => Ok(String::from_utf8_lossy(&bytes).into_owned()),
        other => Err(DriverError::Protocol(format!(
            "expected octet-string at {oid}, got {other:?}"
        ))),
    }
}

/// Issue an SNMP SET for an integer scalar.
pub async fn set_int(
    client: &Snmp2cClient,
    oid: ObjectIdentifier,
    value: i32,
) -> Result<(), DriverError> {
    client
        .set(vec![(oid, ObjectValue::Integer(value))])
        .await
        .map_err(|e| DriverError::Transport(format!("SNMP set {oid}={value}: {e}")))?;
    Ok(())
}
