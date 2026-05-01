# Deploy

## CRD manifests

CRDs are generated directly from the Rust types. Build the controller and
emit them with:

```sh
cargo run -p pductl-controller -- crds > deploy/crds.yaml
```

Re-run after changing any field in `crates/pductl-api/`. The committed
`crds.yaml` is the source of truth for `kubectl apply`.

## Apply order

```sh
kubectl apply -f deploy/namespace.yaml
kubectl apply -f deploy/crds.yaml
kubectl apply -f deploy/rbac.yaml
kubectl apply -f deploy/controller.yaml
```

`example-pdu.yaml` shows a `Pdu` + `Secret` + `PowerGroup` triple. Edit the
IP and community string before applying.

## Image build

Following the mkube pattern (cross-compile arm64, scratch base, podman
push to the local mkube registry):

```sh
cargo build --release --target aarch64-unknown-linux-musl -p pductl-controller
podman build -f Dockerfile.scratch -t registry.mkube.local/pductl-controller:latest .
podman push registry.mkube.local/pductl-controller:latest
```

mkube then pushes to GHCR and rolls the Deployment.
