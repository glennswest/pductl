use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Desired or observed power state for an outlet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum PowerState {
    /// Outlet is energized.
    On,
    /// Outlet is de-energized.
    Off,
    /// Power-cycle (off, then on, after a vendor-defined delay).
    /// Treated as a transient command — observed state will settle to `On`.
    Cycle,
}

/// Reference to an outlet on a `Pdu`. Either by index (1-based, matches the
/// PDU's own numbering) or by the symbolic name declared in `Pdu.spec.outlets`.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum OutletRef {
    /// 1-based outlet number as the PDU itself reports it.
    Index(u32),
    /// Symbolic name declared on the `Pdu` resource.
    Name(String),
}

/// Reference to a key inside a `Secret` in the same namespace.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct SecretKeyRef {
    pub name: String,
    pub key: String,
}
