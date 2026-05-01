# CLAUDE.md — pductl

Project-specific context. Cross-project rules live in `../CLAUDE.md`.

## What this is

A Rust kube-rs controller that exposes PDUs as Kubernetes custom
resources so power state can be managed declaratively (alongside mkube).

## Layout

```
pductl/
├── Cargo.toml                   # workspace
├── crates/
│   ├── pductl-api/              # CRD types (Pdu, PowerGroup)
│   ├── pductl-driver/           # PduDriver trait + per-model drivers
│   └── pductl-controller/       # reconciler binary
└── deploy/
    ├── crds.yaml
    └── controller.yaml
```

## CRDs (group `power.mkube.io/v1alpha1`)

- **Pdu** (Namespaced) — one device. Spec includes `model`, `address`,
  optional `snmp` config, optional named `outlets[]`. Status reports
  per-outlet state and reachability.
- **PowerGroup** (Namespaced) — list of `{pduRef, outlet}` members
  with a single `desiredState` (On/Off/Cycle) and optional staggered
  sequencing. Group of 1 = individual outlet control.

## Driver model

The `PduDriver` trait (`crates/pductl-driver/src/lib.rs`) is the seam.
Implementations live in their own modules:

| Model        | Module                | Transport |
|--------------|-----------------------|-----------|
| `apc-ap7932` | `apc::ap7932`         | SNMPv2c   |

To add a new model, implement `PduDriver` and register it in the
`build_driver` factory.

## Versioning

Single source of truth: `[workspace.package].version` in `/Cargo.toml`.
All crates inherit via `version.workspace = true`.

## Work plan

- [x] Scaffold workspace, Cargo.toml, README, gitignore, CHANGELOG
- [x] `pductl-api`: CRD types + JSONSchema derive
- [x] `pductl-driver`: trait + APC AP7932 SNMPv2c implementation
- [x] `pductl-controller`: reconciler binary, status updates
- [x] `deploy/`: CRD YAML + controller Deployment/RBAC + scratch Dockerfile
- [ ] First local build (`cargo build`) — verify dep set / API surfaces compile cleanly; fix anything that doesn't
- [ ] Cross-compile aarch64-unknown-linux-musl (add target via rustup; may need musl SNMP linkage check)
- [ ] Build + push container image via podman to the mkube registry
- [ ] Apply CRDs and example to the cluster, validate against the real AP7932
- [ ] Regenerate deploy/crds.yaml from `pductl-controller crds` once the binary builds, replacing the preserve-unknown-fields skeleton with full schemas
- [ ] Cut v0.1.0 once the integration test passes

## Notes

- AP7932 OIDs (PowerNet-MIB):
  - control: `.1.3.6.1.4.1.318.1.1.12.3.3.1.1.4.<idx>`
    (1=on, 2=off, 3=reboot, 4=delayedOn, 5=delayedOff, 6=delayedReboot, 7=cancel)
  - state: `.1.3.6.1.4.1.318.1.1.12.3.5.1.1.4.<idx>` (1=on, 2=off)
- SNMP community is read from a Secret — never inline in the CR.
- Build/deploy follows the mkube pattern: cross-compile arm64, scratch
  image, `podman` (not docker), push to local mkube registry.
