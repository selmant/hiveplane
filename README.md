# Hiveplane

Hiveplane is a Kubernetes-native runtime control plane for AI agent workloads.
It provides custom resources for declaring agents and tasks, an operator that
reconciles those resources, and a sidecar gateway path for provider traffic,
metering, budget enforcement, and runtime reporting.

Hiveplane began as an experimental commercial prototype and is now published as
an open-source foundation for inspection, adaptation, and further development.
The repository is provided as-is under the Apache License 2.0.

## Components

- `hiveplane-operator` reconciles `Agent` and `AgentTask` resources.
- `hiveplane-proxy` runs beside agent workloads and forwards LLM provider traffic
  with auth injection, metering, and local enforcement.
- `hiveplane-ctrl` centralizes sidecar streams, budget state, and enforcement
  updates inside the cluster.
- `hiveplane-api` exposes hosted control-plane APIs for owners, clusters,
  resources, quotas, history, audit events, billing, and bootstrap bundles.
- `hivectl` provides a CLI for inspecting and operating Hiveplane resources.
- `apps/hiveplane-web` contains the workspace UI.

## Repository Layout

- `crates/hiveplane-core`: CRD types and shared runtime contracts.
- `crates/hiveplane-operator`: Kubernetes operator and webhook logic.
- `crates/hiveplane-proxy`: LLM gateway sidecar.
- `crates/hiveplane-ctrl`: in-cluster control service.
- `crates/hiveplane-api`: hosted API service.
- `crates/hiveplane-cli`: `hivectl`.
- `crates/hiveplane-history`: history storage backends.
- `deploy/helm/hiveplane`: Helm chart.
- `examples`: sample agents and tasks.
- `scripts/ci`: maintained build, lint, test, and integration wrappers.

## Requirements

Core development:

- Rust stable toolchain
- Node.js and npm for the web app

Cluster and integration flows:

- Docker
- kind
- kubectl
- Helm
- jq
- curl

## Build And Test

Run the maintained CI path from the repository root:

```sh
bash scripts/ci/ci.sh
```

Useful focused gates:

```sh
bash scripts/ci/fast.sh
bash scripts/ci/build.sh
bash scripts/ci/lint.sh
bash scripts/ci/test.sh
bash scripts/ci/integration.sh
```

Optional integration modes:

```sh
bash scripts/ci/integration.sh --with-s3-history
bash scripts/ci/integration.sh --runtime-lab
bash scripts/ci/integration.sh --hosted-demo
bash scripts/ci/integration.sh --browser-mocked
```

Operator live tests require a disposable kind cluster:

```sh
HIVEPLANE_LIVE_TESTS=1 cargo test -p hiveplane-operator --test live_operator_kind -- --ignored
```

## CRDs

The authoritative schema source is in
`crates/hiveplane-core/src/types/*.rs`.

Generate and apply CRDs:

```sh
cargo run -p hiveplane-core --bin crdgen | kubectl apply -f -
```

Hiveplane currently defines:

- `Agent`
- `AgentTask`

## Helm

Render the chart:

```sh
helm template hiveplane deploy/helm/hiveplane
```

Install into a cluster:

```sh
helm upgrade --install hiveplane deploy/helm/hiveplane \
  --namespace hiveplane-system \
  --create-namespace
```

Chart notes:

- CRDs are generated from Rust and should be installed separately.
- `global.registry` defaults to `ghcr.io/hiveplane`.
- component image tags default to `Chart.yaml` `appVersion` when left empty.
- `profile=production` enables stricter chart validation for production
  settings.

## Examples

Install the CRDs before applying examples.

```sh
kubectl apply -f examples/simple-agent.yaml
kubectl apply -f examples/task-with-approval.yaml
kubectl apply -f examples/agent-with-safety.yaml
```

The echo sample includes a small Python runtime image and RBAC. Build and push
the image to a registry your cluster can pull from, then apply the RBAC:

```sh
kubectl apply -f examples/echo-agent/rbac.yaml
```

## CLI

`hivectl` supports:

- `get`
- `describe`
- `create`
- `delete`
- `logs`
- `run`
- `task-rerun`
- `history list`
- `history get`

Common flags:

- `-n` / `--namespace`
- `-A` / `--all-namespaces`

Resource aliases:

- agents: `agent`, `agents`, `ag`
- tasks: `task`, `tasks`, `agenttask`, `agenttasks`, `at`

## Local Runtime Workflows

Run the full local lab lifecycle:

```sh
bash scripts/ci/e2e.sh
```

Run the hosted demo lifecycle:

```sh
bash scripts/ci/demo.sh
```

The hosted demo brings up the API, workspace UI, demo database, and runtime
cluster. It requires the cluster tooling listed in Requirements plus Node.js,
npm, jq, curl, and tar.

## Billing

Hosted signup and plan checkout stay disabled unless billing variables are set
in the hosted API environment.

Required variables:

- `HIVEPLANE_IYZICO_API_KEY`
- `HIVEPLANE_IYZICO_SECRET_KEY`
- `HIVEPLANE_IYZICO_CALLBACK_URL`
- `HIVEPLANE_IYZICO_PLAN_LAUNCH`
- `HIVEPLANE_IYZICO_PLAN_GROWTH`
- `HIVEPLANE_IYZICO_PLAN_SCALE`

Optional variables:

- `HIVEPLANE_IYZICO_BASE_URL`, default `https://sandbox-api.iyzipay.com`
- `HIVEPLANE_IYZICO_LOCALE`, default `en`

`HIVEPLANE_IYZICO_CALLBACK_URL` should point to the hosted API bridge:

```text
https://<api-origin>/v1/billing/hosted-return
```

The API bridge accepts the provider return and redirects the browser to
`/billing/return` in the workspace UI.

## Contract Validation

Use these checks before publishing chart or CRD changes:

```sh
cargo run -p hiveplane-core --bin crdgen | kubectl apply -f -
kubectl apply --dry-run=server -f examples/simple-agent.yaml
helm template hiveplane deploy/helm/hiveplane
```

## License

See `LICENSE`.
