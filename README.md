# pductl

Kubernetes controller for managing Power Distribution Units (PDUs) as
custom resources. Designed to plug into [mkube](https://github.com/glennswest/mkube)
so power state can be driven declaratively alongside other infrastructure.

## Status

Pre-1.0, in active development. APIs may change.

## CRDs

`power.mkube.io/v1alpha1`

| Kind         | Scope      | Purpose                                                   |
|--------------|------------|-----------------------------------------------------------|
| `Pdu`        | Namespaced | A physical PDU device (model, address, credentials).     |
| `PowerGroup` | Namespaced | Desired power state for one or more outlets across PDUs. |

A "group of one" covers individual outlet control, so there is no separate
`PowerOutlet` resource.

## Supported PDU models

| Model          | Vendor | Transport | Status |
|----------------|--------|-----------|--------|
| `apc-ap7932`   | APC    | SNMPv2c   | initial implementation |

The driver layer is pluggable; new models slot in by implementing the
`PduDriver` trait in `crates/pductl-driver`.

## Workspace layout

- `crates/pductl-api` — CRD types (`Pdu`, `PowerGroup`).
- `crates/pductl-driver` — driver trait + per-model implementations.
- `crates/pductl-controller` — kube-rs reconciler binary.
- `deploy/` — CRD manifests and controller deployment.

## Build

```sh
cargo build --release
```

## Quick example

```yaml
apiVersion: power.mkube.io/v1alpha1
kind: Pdu
metadata:
  name: rack1-pdu
  namespace: power
spec:
  model: apc-ap7932
  address: 192.168.1.50
  snmp:
    version: V2c
    communityRef:
      name: pdu-snmp
      key: community
  outlets:
    - index: 1
      name: rose1-psu-a
    - index: 2
      name: rose1-psu-b
---
apiVersion: power.mkube.io/v1alpha1
kind: PowerGroup
metadata:
  name: rose1
  namespace: power
spec:
  desiredState: On
  members:
    - pduRef: rack1-pdu
      outlet:
        name: rose1-psu-a
    - pduRef: rack1-pdu
      outlet:
        name: rose1-psu-b
  sequence:
    delayMs: 500
```
