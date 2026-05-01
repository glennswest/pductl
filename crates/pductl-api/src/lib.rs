//! CRD types for the `power.mkube.io/v1alpha1` API group.

pub mod common;
pub mod pdu;
pub mod powergroup;

pub use common::{OutletRef, PowerState, SecretKeyRef};
pub use pdu::{Pdu, PduSpec, PduStatus, OutletSpec, OutletStatus, SnmpConfig, SnmpVersion};
pub use powergroup::{
    GroupMember, PowerGroup, PowerGroupSpec, PowerGroupStatus, MemberStatus, SequenceSpec,
};

/// API group used by every CRD in this crate.
pub const GROUP: &str = "power.mkube.io";

/// API version used by every CRD in this crate.
pub const VERSION: &str = "v1alpha1";
