# Changelog

## [Unreleased]

### 2026-05-01
- **chore:** Initialize Rust workspace, README, gitignore, and project CLAUDE.md.
- **feat:** Add `pductl-api` crate with `Pdu` and `PowerGroup` CRD types under `power.mkube.io/v1alpha1`.
- **feat:** Add `pductl-driver` crate with the `PduDriver` trait, factory, and APC AP7932 SNMPv2c implementation against PowerNet-MIB.
- **feat:** Add `pductl-controller` binary: kube-rs reconcilers for `Pdu` and `PowerGroup`, `Secret`-backed credential resolution, server-side-apply status patching, and a `crds` subcommand that emits CRD YAML.
- **feat:** Add deploy manifests (namespace, CRD skeleton, RBAC, controller Deployment, end-to-end example) and the scratch Dockerfile for the mkube arm64 build pattern.
