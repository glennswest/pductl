use kube::CustomResource;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::common::{OutletRef, PowerState};

/// A logical group of outlets to be driven to the same desired state. Members
/// may live on different `Pdu` resources, so `PowerGroup` handles both
/// individual outlet control (one member) and rack-wide groups.
#[derive(Clone, Debug, CustomResource, Serialize, Deserialize, JsonSchema)]
#[kube(
    group = "power.mkube.io",
    version = "v1alpha1",
    kind = "PowerGroup",
    plural = "powergroups",
    shortname = "pgrp",
    namespaced,
    status = "PowerGroupStatus",
    printcolumn = r#"{"name":"Desired","type":"string","jsonPath":".spec.desiredState"}"#,
    printcolumn = r#"{"name":"Members","type":"integer","jsonPath":".status.memberCount"}"#,
    printcolumn = r#"{"name":"Ready","type":"integer","jsonPath":".status.readyCount"}"#,
    printcolumn = r#"{"name":"Age","type":"date","jsonPath":".metadata.creationTimestamp"}"#
)]
#[serde(rename_all = "camelCase")]
pub struct PowerGroupSpec {
    /// State to drive every member to.
    pub desired_state: PowerState,

    /// Members of the group. Must be non-empty.
    pub members: Vec<GroupMember>,

    /// Optional staggered sequencing (e.g. delay between PSU power-ons).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sequence: Option<SequenceSpec>,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct GroupMember {
    /// Name of a `Pdu` resource in the same namespace.
    pub pdu_ref: String,
    pub outlet: OutletRef,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SequenceSpec {
    /// Delay applied between each member transition, in milliseconds.
    pub delay_ms: u32,

    /// Optional explicit ordering: indices into `spec.members`. If unset,
    /// members are processed in their declared order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub order: Vec<u32>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PowerGroupStatus {
    /// Total members in spec.
    #[serde(default)]
    pub member_count: u32,

    /// Number of members observed in the desired state.
    #[serde(default)]
    pub ready_count: u32,

    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub members: Vec<MemberStatus>,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_observed_at: Option<String>,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_error: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct MemberStatus {
    pub pdu_ref: String,
    pub outlet_index: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outlet_name: Option<String>,
    pub state: PowerState,
}
