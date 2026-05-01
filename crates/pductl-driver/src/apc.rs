//! APC PDU drivers. All current models share the PowerNet-MIB (enterprise
//! number 318) so SNMP plumbing is shared in [`snmp`]; per-model wrappers
//! live in submodules.

pub mod ap7932;
mod snmp;
