#!/usr/bin/env bash
set -euo pipefail

# shellcheck source=lib.sh
source "$(cd "$(dirname "$0")" && pwd)/lib.sh"

# Set MINIO_ACCESS_KEY and MINIO_SECRET_KEY env vars in CI; defaults are for local dev only
MINIO_ACCESS_KEY="${MINIO_ACCESS_KEY:-minioadmin}"
MINIO_SECRET_KEY="${MINIO_SECRET_KEY:-minioadmin}"

# ---------------------------------------------------------------------------
# Hiveplane local lab bootstrap — idempotent.
#
# Usage:  bash scripts/lab/up.sh
#
# Brings up a kind cluster named "hiveplane-lab" with:
#   - CRDs installed
#   - RBAC for the echo-agent example
#   - MinIO deployed with a history bucket and credentials secret
#   - MinIO port-forward on 127.0.0.1:9000
#   - hiveplane-operator running in the background (PID tracked)
#
# Running a second time is safe: existing resources are reused.
# ---------------------------------------------------------------------------

# ---------------------------------------------------------------------------
# Step 1 — Kind cluster (idempotent)
# ---------------------------------------------------------------------------

info "Step 1: kind cluster"
if ! kind get clusters 2>/dev/null | grep -q "^${CLUSTER_NAME}$"; then
    info "Creating kind cluster '${CLUSTER_NAME}'..."
    kind create cluster --name "$CLUSTER_NAME" --wait 60s
    ok "Cluster created"
else
    ok "Cluster '${CLUSTER_NAME}' already exists — skipping create"
fi

# ---------------------------------------------------------------------------
# Step 2 — Build and load proxy image
# ---------------------------------------------------------------------------

info "Step 2: proxy image"
docker build -t "$PROXY_IMAGE" -f "$ROOT_DIR/Dockerfile.proxy" "$ROOT_DIR"
kind load docker-image "$PROXY_IMAGE" --name "$CLUSTER_NAME"
ok "Proxy image built and loaded"

# ---------------------------------------------------------------------------
# Step 3 — Build and load echo-agent image
# ---------------------------------------------------------------------------

info "Step 3: echo-agent image"
docker build -t "$ECHO_AGENT_IMAGE" "$ROOT_DIR/examples/echo-agent"
kind load docker-image "$ECHO_AGENT_IMAGE" --name "$CLUSTER_NAME"
ok "Echo-agent image built and loaded"

# ---------------------------------------------------------------------------
# Step 4 — Install CRDs
# ---------------------------------------------------------------------------

info "Step 4: CRDs"
cargo run --manifest-path "$ROOT_DIR/Cargo.toml" --bin crdgen | kubectl apply --validate=false -f -
for crd in agents.hiveplane.dev agenttasks.hiveplane.dev; do
    kubectl wait --for=condition=Established "crd/$crd" --timeout=30s
done
ok "CRDs established"

# ---------------------------------------------------------------------------
# Step 5 — Apply RBAC
# ---------------------------------------------------------------------------

info "Step 5: RBAC"
kubectl apply --validate=false -f "$ROOT_DIR/examples/echo-agent/rbac.yaml"
ok "RBAC applied"

# ---------------------------------------------------------------------------
# Step 6 — Deploy MinIO (idempotent)
# ---------------------------------------------------------------------------

info "Step 6: MinIO"
if ! kubectl get deployment minio >/dev/null 2>&1; then
    info "Deploying MinIO..."
    cat <<'YAML' | kubectl apply --validate=false -f -
apiVersion: apps/v1
kind: Deployment
metadata:
  name: minio
  namespace: default
spec:
  replicas: 1
  selector:
    matchLabels:
      app: minio
  template:
    metadata:
      labels:
        app: minio
    spec:
      containers:
        - name: minio
          image: minio/minio:latest
          args: ["server", "/data", "--console-address", ":9001"]
          env:
            - name: MINIO_ROOT_USER
              value: minioadmin
            - name: MINIO_ROOT_PASSWORD
              value: minioadmin
          ports:
            - containerPort: 9000
            - containerPort: 9001
---
apiVersion: v1
kind: Service
metadata:
  name: minio
  namespace: default
spec:
  selector:
    app: minio
  ports:
    - name: api
      port: 9000
      targetPort: 9000
    - name: console
      port: 9001
      targetPort: 9001
---
YAML
    kubectl rollout status deployment/minio --timeout=90s
    ok "MinIO deployed"
else
    ok "MinIO deployment already exists — skipping"
fi

info "Ensuring history bucket exists..."
MINIO_BOOTSTRAP_POD="minio-client-bootstrap-$(date +%s)-$RANDOM"
kubectl run "$MINIO_BOOTSTRAP_POD" --attach --rm --restart=Never --image=minio/mc:latest \
    --command -- /bin/sh -c \
    "mc alias set local http://${MINIO_SERVICE_HOST} ${MINIO_ACCESS_KEY} ${MINIO_SECRET_KEY} >/dev/null && mc mb --ignore-existing local/${MINIO_BUCKET} >/dev/null"
ok "History bucket ensured"

# Create the credentials secret (idempotent via --dry-run + apply)
if ! kubectl get secret history-s3-creds >/dev/null 2>&1; then
    info "Creating history-s3-creds secret..."
    kubectl create secret generic history-s3-creds \
        --from-literal=access-key-id="${MINIO_ACCESS_KEY}" \
        --from-literal=secret-access-key="${MINIO_SECRET_KEY}" \
        --from-literal=region=us-east-1 \
        --from-literal=endpoint-url="http://${MINIO_SERVICE_HOST}" \
        --from-literal=allow-http=true \
        --dry-run=client -o yaml | kubectl apply --validate=false -f -
    ok "Credentials secret created"
else
    ok "history-s3-creds secret already exists — skipping"
fi

# ---------------------------------------------------------------------------
# Step 7 — Start port-forward (idempotent)
# ---------------------------------------------------------------------------

info "Step 7: MinIO port-forward"
_pf_running=false
if [[ -f "$PORT_FORWARD_PID_FILE" ]]; then
    _pf_pid="$(cat "$PORT_FORWARD_PID_FILE")"
    if kill -0 "$_pf_pid" 2>/dev/null; then
        _pf_running=true
    fi
fi

if [[ "$_pf_running" == "true" ]]; then
    ok "Port-forward already running (PID $_pf_pid)"
else
    nohup kubectl port-forward svc/minio 9000:9000 >"$MINIO_PORT_FORWARD_LOG" 2>&1 &
    echo $! >"$PORT_FORWARD_PID_FILE"
    wait_for_port_forward || fail "MinIO port-forward never became reachable on 127.0.0.1:9000"
    ok "Port-forward started (PID $(cat "$PORT_FORWARD_PID_FILE"))"
fi

# ---------------------------------------------------------------------------
# Step 8 — Start operator (idempotent)
# ---------------------------------------------------------------------------

operator_pid_matches() {
    local pid="$1"
    [[ -n "$pid" ]] || return 1
    ps -p "$pid" -o command= 2>/dev/null | grep -Eq \
        '(^|[[:space:]])(/usr/local/bin/hiveplane-operator|[^[:space:]]*(target|cargo-target)/debug/hiveplane-operator)([[:space:]]|$)'
}

info "Step 8: hiveplane-operator"
_op_running=false
if [[ -f "$OPERATOR_PID_FILE" ]]; then
    _op_pid="$(cat "$OPERATOR_PID_FILE")"
    if kill -0 "$_op_pid" 2>/dev/null && operator_pid_matches "$_op_pid"; then
        _op_running=true
    fi
fi

if [[ "$_op_running" != "true" ]]; then
    _op_pid="$(
        ps -eo pid=,command= | awk '
            /(^|[[:space:]])(\/usr\/local\/bin\/hiveplane-operator|[^[:space:]]*(target|cargo-target)\/debug\/hiveplane-operator)([[:space:]]|$)/ {
                print $1
                exit
            }
        ' || true
    )"
    if [[ -n "${_op_pid:-}" ]]; then
        _op_running=true
        echo "$_op_pid" >"$OPERATOR_PID_FILE"
    fi
fi

if [[ "$_op_running" == "true" ]]; then
    ok "Operator already running (PID $_op_pid)"
else
    cargo build --manifest-path "$ROOT_DIR/Cargo.toml" --bin hiveplane-operator >/dev/null
    _op_bin="${CARGO_TARGET_DIR:-$ROOT_DIR/target}/debug/hiveplane-operator"
    AWS_ACCESS_KEY_ID="${MINIO_ACCESS_KEY}" \
    AWS_SECRET_ACCESS_KEY="${MINIO_SECRET_KEY}" \
    AWS_DEFAULT_REGION=us-east-1 \
    AWS_ENDPOINT_URL="${MINIO_HOST_ENDPOINT}" \
    AWS_ALLOW_HTTP=true \
    RUST_LOG=info,kube=warn \
    HIVEPLANE_OPERATOR_NAMESPACE=default \
    HIVEPLANE_METERING_GRPC_TOKEN=lab-shared-secret \
    HIVEPLANE_PROXY_IMAGE="$PROXY_IMAGE" \
    nohup "$_op_bin" >"$OPERATOR_LOG" 2>&1 &
    echo $! >"$OPERATOR_PID_FILE"
    sleep 5
    _op_pid="$(cat "$OPERATOR_PID_FILE")"
    if ! kill -0 "$_op_pid" 2>/dev/null; then
        fail "Operator crashed at startup — see $OPERATOR_LOG"
    fi
    ok "Operator started (PID $_op_pid)"
fi

# ---------------------------------------------------------------------------
# Step 9 — metering gRPC bridge (Service + Endpoints pointing to host:9091)
# ---------------------------------------------------------------------------
# Proxy sidecars inside kind try to reach hiveplane-operator.default:9091.
# Since the operator runs on the host (not in kind), we wire a headless
# Service + manual Endpoints to the kind-network gateway IP.

info "Step 9: metering gRPC bridge"
_KIND_GATEWAY=$(docker inspect "${CLUSTER_NAME}-control-plane" \
    --format '{{range .NetworkSettings.Networks}}{{.Gateway}}{{end}}' 2>/dev/null || echo "172.18.0.1")
info "Kind gateway (host): ${_KIND_GATEWAY}"

kubectl apply --validate=false -f - <<YAML
apiVersion: v1
kind: Service
metadata:
  name: hiveplane-operator
  namespace: default
spec:
  ports:
    - name: grpc-metering
      port: 9091
      targetPort: 9091
      protocol: TCP
---
apiVersion: v1
kind: Endpoints
metadata:
  name: hiveplane-operator
  namespace: default
subsets:
  - addresses:
      - ip: "${_KIND_GATEWAY}"
    ports:
      - name: grpc-metering
        port: 9091
        protocol: TCP
YAML
ok "metering gRPC bridge applied (→ ${_KIND_GATEWAY}:9091)"

# ---------------------------------------------------------------------------
# Summary
# ---------------------------------------------------------------------------

echo ""
echo "========================================="
echo "  Hiveplane Lab is UP"
echo "========================================="
info "Cluster:      ${CLUSTER_NAME}"
info "Operator PID: $(cat "$OPERATOR_PID_FILE" 2>/dev/null || echo 'unknown')"
info "Operator log: ${OPERATOR_LOG}"
info "MinIO:        ${MINIO_HOST_ENDPOINT}  (bucket: ${MINIO_BUCKET})"
echo ""
info "To run experiment scenarios:"
info "  kubectl apply -f examples/echo-agent/   # or your own manifests"
echo ""
info "To stop the lab:"
info "  bash scripts/lab/down.sh"
echo ""
