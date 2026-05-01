use kube::CustomResource;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::common::{PowerState, SecretKeyRef};

/// A physical Power Distribution Unit. The `model` field selects the driver
/// implementation that knows how to talk to it.
#[derive(Clone, Debug, CustomResource, Serialize, Deserialize, JsonSchema)]
#[kube(
    group = "power.mkube.io",
    version = "v1alpha1",
    kind = "Pdu",
    plural = "pdus",
    shortname = "pdu",
    namespaced,
    status = "PduStatus",
    printcolumn = r#"{"name":"Model","type":"string","jsonPath":".spec.model"}"#,
    printcolumn = r#"{"name":"Address","type":"string","jsonPath":".spec.address"}"#,
    printcolumn = r#"{"name":"Reachable","type":"boolean","jsonPath":".status.reachable"}"#,
    printcolumn = r#"{"name":"Age","type":"date","jsonPath":".metadata.creationTimestamp"}"#
)]
#[serde(rename_all = "camelCase")]
pub struct PduSpec {
    /// Driver selector. Examples: `apc-ap7932`.
    pub model: String,

    /// Hostname or IP address of the management interface.
    pub address: String,

    /// Override the default management port for this transport (e.g. SNMP 161).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,

    /// SNMP transport configuration. Required for SNMP-based models.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snmp: Option<SnmpConfig>,

    /// Total outlet count. If omitted the driver may auto-detect.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outlet_count: Option<u32>,

    /// Optional per-outlet metadata. Outlets not listed here are still
    /// reachable by index.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub outlets: Vec<OutletSpec>,

    /// Reconcile/poll interval as a humantime string (e.g. `30s`, `1m`).
    /// Defaults to 30s when unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub poll_interval: Option<String>,
}

/// Per-outlet spec entry. Lets users name outlets and pin a desired state at
/// the device level (independent of any `PowerGroup` membership).
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct OutletSpec {
    /// 1-based outlet index as the PDU reports it.
    pub index: u32,

    /// Optional symbolic name. Must be unique within the `Pdu`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,

    /// Optional desired state for this outlet, applied directly. Overridden
    /// at runtime by any `PowerGroup` that includes this outlet — last-write
    /// wins, so prefer one or the other.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub desired_state: Option<PowerState>,
}

/// SNMP transport configuration.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SnmpConfig {
    pub version: SnmpVersion,

    /// Community string, supplied via Secret. Required for V2c.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub community_ref: Option<SecretKeyRef>,
    // Room for SnmpV3Config later. v3 intentionally omitted in v0.1.
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum SnmpVersion {
    V2c,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PduStatus {
    /// Whether the controller could reach the PDU on the last poll.
    #[serde(default)]
    pub reachable: bool,

    /// Reported model string (often more specific than `spec.model`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,

    /// Reported firmware version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub firmware: Option<String>,

    /// One entry per outlet known on the device.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub outlets: Vec<OutletStatus>,

    /// RFC3339 timestamp of the most recent successful observation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_observed_at: Option<String>,

    /// Human-readable last error if the most recent reconcile failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_error: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct OutletStatus {
    pub index: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub state: PowerState,
}
