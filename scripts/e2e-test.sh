#!/usr/bin/env bash
set -euo pipefail

CLUSTER_NAME="hiveplane-e2e"
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
ROOT_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
MINIO_SERVICE_HOST="minio.default.svc.cluster.local:9000"
MINIO_HOST_ENDPOINT="http://127.0.0.1:9000"
MINIO_BUCKET="hiveplane-history"
# Set MINIO_ACCESS_KEY and MINIO_SECRET_KEY env vars in CI; defaults are for local dev only
MINIO_ACCESS_KEY="${MINIO_ACCESS_KEY:-minioadmin}"
MINIO_SECRET_KEY="${MINIO_SECRET_KEY:-minioadmin}"
OPERATOR_LOG="${TMPDIR:-/tmp}/hiveplane-e2e-operator.log"
MINIO_PORT_FORWARD_LOG="${TMPDIR:-/tmp}/hiveplane-e2e-minio-port-forward.log"

dump_debug() {
    echo ""
    echo "==> Debug: AgentTask"
    kubectl get agenttask echo-test-task -o yaml 2>/dev/null || true
    echo ""
    echo "==> Debug: Agent"
    kubectl get agent echo-agent -o yaml 2>/dev/null || true
    echo ""
    echo "==> Debug: Pods"
    kubectl get pods -o wide 2>/dev/null || true
    echo ""
    echo "==> Debug: Recent agent pod logs"
    for pod in $(kubectl get pods -l hiveplane.dev/agent=echo-agent -o jsonpath='{range .items[*]}{.metadata.name}{"\n"}{end}' 2>/dev/null || true); do
        echo "-- describe: ${pod}"
        kubectl describe pod "$pod" 2>/dev/null || true
        echo "-- logs: ${pod} (agent)"
        kubectl logs "$pod" -c agent --tail=80 2>/dev/null || true
        echo "-- logs: ${pod} (proxy)"
        kubectl logs "$pod" -c hiveplane-proxy --tail=80 2>/dev/null || true
        echo "-- previous logs: ${pod} (proxy)"
        kubectl logs "$pod" -c hiveplane-proxy --previous --tail=80 2>/dev/null || true
    done
    echo ""
    echo "==> Debug: Operator log tail"
    tail -n 80 "$OPERATOR_LOG" 2>/dev/null || true
}

fail() {
    echo "FAIL: $1"
    dump_debug
    exit 1
}

cleanup() {
    echo "==> Stopping operator..."
    if [[ -n "${OPERATOR_PID:-}" ]]; then
        kill "$OPERATOR_PID" 2>/dev/null || true
        wait "$OPERATOR_PID" 2>/dev/null || true
    fi
    echo "==> Stopping MinIO port-forward..."
    if [[ -n "${MINIO_PORT_FORWARD_PID:-}" ]]; then
        kill "$MINIO_PORT_FORWARD_PID" 2>/dev/null || true
        wait "$MINIO_PORT_FORWARD_PID" 2>/dev/null || true
    fi
    echo "==> Deleting kind cluster..."
    kind delete cluster --name "$CLUSTER_NAME" 2>/dev/null || true
}
trap cleanup EXIT

current_agent_pod() {
    kubectl get pods -l hiveplane.dev/agent=echo-agent -o jsonpath='{range .items[*]}{.metadata.name}{"\n"}{end}' \
        2>/dev/null | tail -n 1
}

pod_is_ready() {
    local pod="$1"
    local phase ready
    phase="$(kubectl get pod "$pod" -o jsonpath='{.status.phase}' 2>/dev/null || true)"
    ready="$(kubectl get pod "$pod" -o jsonpath='{range .status.conditions[?(@.type=="Ready")]}{.status}{end}' 2>/dev/null || true)"
    [[ "$phase" == "Running" && "$ready" == "True" ]]
}

wait_for_agent_pod_running() {
    for _ in $(seq 1 60); do
        local pod
        pod="$(current_agent_pod)"
        if [[ -n "$pod" ]] && pod_is_ready "$pod"; then
            echo "$pod"
            return 0
        fi
        sleep 2
    done
    return 1
}

wait_for_replacement_pod() {
    local previous_pod="$1"
    for _ in $(seq 1 60); do
        local pod
        pod="$(current_agent_pod)"
        if [[ -n "$pod" && "$pod" != "$previous_pod" ]] && pod_is_ready "$pod"; then
            echo "$pod"
            return 0
        fi
        sleep 2
    done
    return 1
}

wait_for_task_pending_retry() {
    for _ in $(seq 1 90); do
        local phase
        phase="$(kubectl get agenttask echo-test-task -o jsonpath='{.status.phase}' 2>/dev/null || true)"
        if [[ "$phase" == "Pending" ]]; then
            return 0
        fi
        sleep 2
    done
    return 1
}

wait_for_task_succeeded() {
    for _ in $(seq 1 120); do
        local phase
        phase="$(kubectl get agenttask echo-test-task -o jsonpath='{.status.phase}' 2>/dev/null || true)"
        if [[ "$phase" == "Succeeded" ]]; then
            return 0
        fi
        if [[ "$phase" == "Failed" ]]; then
            return 1
        fi
        sleep 2
    done
    return 1
}

wait_for_port_forward() {
    for _ in $(seq 1 30); do
        if python3 - <<'PY' >/dev/null 2>&1
import socket
s = socket.socket()
try:
    s.connect(("127.0.0.1", 9000))
except OSError:
    raise SystemExit(1)
finally:
    s.close()
PY
        then
            return 0
        fi
        sleep 1
    done
    return 1
}

minio_exec() {
    kubectl exec minio-client -- /bin/sh -c \
        "mc alias set local http://${MINIO_SERVICE_HOST} ${MINIO_ACCESS_KEY} ${MINIO_SECRET_KEY} >/dev/null && $1"
}

echo "==> Creating kind cluster..."
kind create cluster --name "$CLUSTER_NAME" --wait 60s

echo "==> Building operator..."
cargo build --manifest-path "$ROOT_DIR/Cargo.toml" >/dev/null

echo "==> Building proxy image..."
docker build -t ghcr.io/hiveplane/hiveplane-proxy:0.1.0 -f "$ROOT_DIR/Dockerfile.proxy" "$ROOT_DIR"

echo "==> Loading proxy image into kind..."
kind load docker-image ghcr.io/hiveplane/hiveplane-proxy:0.1.0 --name "$CLUSTER_NAME"

echo "==> Building echo-agent image..."
docker build -t hiveplane-echo-agent:test "$ROOT_DIR/examples/echo-agent"
kind load docker-image hiveplane-echo-agent:test --name "$CLUSTER_NAME"

echo "==> Installing CRDs..."
cargo run --manifest-path "$ROOT_DIR/Cargo.toml" --bin crdgen | kubectl apply -f -
for crd in agents.hiveplane.dev agenttasks.hiveplane.dev; do
    kubectl wait --for=condition=Established "crd/$crd" --timeout=30s
done

echo "==> Installing agent RBAC..."
kubectl apply -f "$ROOT_DIR/examples/echo-agent/rbac.yaml"

echo "==> Deploying MinIO and client helper..."
cat <<'EOF' | kubectl apply -f -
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
              value: ${MINIO_ACCESS_KEY}
            - name: MINIO_ROOT_PASSWORD
              value: ${MINIO_SECRET_KEY}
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
apiVersion: v1
kind: Pod
metadata:
  name: minio-client
  namespace: default
spec:
  restartPolicy: Never
  containers:
    - name: mc
      image: minio/mc:latest
      command: ["/bin/sh", "-c", "sleep 3600"]
EOF
kubectl rollout status deployment/minio --timeout=90s
kubectl wait --for=condition=Ready pod/minio-client --timeout=90s

echo "==> Creating history bucket..."
minio_exec "mc mb --ignore-existing local/${MINIO_BUCKET} >/dev/null"

echo "==> Creating history credential secret..."
kubectl create secret generic history-s3-creds \
    --from-literal=access-key-id="${MINIO_ACCESS_KEY}" \
    --from-literal=secret-access-key="${MINIO_SECRET_KEY}" \
    --from-literal=region=us-east-1 \
    --from-literal=endpoint-url=http://${MINIO_SERVICE_HOST} \
    --from-literal=allow-http=true \
    --dry-run=client -o yaml | kubectl apply -f -

echo "==> Starting MinIO port-forward for host operator..."
kubectl port-forward svc/minio 9000:9000 >"$MINIO_PORT_FORWARD_LOG" 2>&1 &
MINIO_PORT_FORWARD_PID=$!
wait_for_port_forward || fail "MinIO port-forward never became reachable"

echo "==> Starting operator..."
AWS_ACCESS_KEY_ID="${MINIO_ACCESS_KEY}" \
AWS_SECRET_ACCESS_KEY="${MINIO_SECRET_KEY}" \
AWS_DEFAULT_REGION=us-east-1 \
AWS_ENDPOINT_URL="${MINIO_HOST_ENDPOINT}" \
AWS_ALLOW_HTTP=true \
RUST_LOG=info,kube=warn \
cargo run --manifest-path "$ROOT_DIR/Cargo.toml" --bin hiveplane-operator >"$OPERATOR_LOG" 2>&1 &
OPERATOR_PID=$!
sleep 5
if ! kill -0 "$OPERATOR_PID" 2>/dev/null; then
    fail "operator crashed at startup"
fi

echo ""
echo "========================================="
echo "  E2E: Recovery And History Proof"
echo "========================================="

echo "==> Creating Agent..."
cat <<'EOF' | kubectl apply -f -
apiVersion: hiveplane.dev/v1alpha1
kind: Agent
metadata:
  name: echo-agent
  namespace: default
spec:
  image: hiveplane-echo-agent:test
  runtime: python
EOF

echo "==> Creating history-enabled Agent..."
cat <<'EOF' | kubectl apply -f -
apiVersion: hiveplane.dev/v1alpha1
kind: Agent
metadata:
  name: echo-agent
  namespace: default
spec:
  agentRef: echo-agent
  scaling:
    minReplicas: 1
    maxReplicas: 1
  budget:
    maxTokensPerHour: 1000
    maxCostPerDay: 10
    action: alert
  historyConfig:
    ttl: "7d"
    backend: s3
    root: hiveplane-history
    credentialsSecret: history-s3-creds
    recoveryMode: resume
EOF

echo "==> Waiting for initial agent pod..."
INITIAL_POD="$(wait_for_agent_pod_running)" || fail "initial agent pod never reached Running"
echo "==> Initial pod: ${INITIAL_POD}"

echo "==> Creating retrying AgentTask..."
cat <<'EOF' | kubectl apply -f -
apiVersion: hiveplane.dev/v1alpha1
kind: AgentTask
metadata:
  name: echo-test-task
  namespace: default
spec:
  agentRef: echo-agent
  retries: 1
  input:
    prompt: "RETRY_ONCE: prove runtime recovery and history capture"
  timeout: "2m"
EOF

echo "==> Waiting for the first attempt to fail and queue a retry..."
wait_for_task_pending_retry || fail "task never returned to Pending for retry"

INITIAL_LOGS="$(kubectl logs "$INITIAL_POD" --tail=200 2>/dev/null || true)"
echo "$INITIAL_LOGS" | grep -E "RECOVERY_MARKER .*attempt=1 .*recovered=false" >/dev/null \
    || fail "initial pod logs did not show a recovery marker without recovered context"

echo "==> Deleting the first pod to force replacement before retry..."
kubectl delete pod "$INITIAL_POD" --wait=true

echo "==> Waiting for replacement pod..."
REPLACEMENT_POD="$(wait_for_replacement_pod "$INITIAL_POD")" || fail "replacement pod never reached Running"
echo "==> Replacement pod: ${REPLACEMENT_POD}"

echo "==> Waiting for the retried task to succeed..."
wait_for_task_succeeded || fail "task never succeeded after replacement"

REPLACEMENT_LOGS="$(kubectl logs "$REPLACEMENT_POD" --tail=200 2>/dev/null || true)"
echo "$REPLACEMENT_LOGS" | grep -E "RECOVERY_MARKER .*attempt=2 .*recovered=true .*count=[1-9]" >/dev/null \
    || fail "replacement pod logs did not show non-empty recovered context"

echo "==> Verifying AgentTask status fields..."
TASK_JSON="$(kubectl get agenttask echo-test-task -o json)"
python3 -c '
import json
import sys

task = json.load(sys.stdin)
status = task.get("status", {})
required = {
    "historyRef": status.get("historyRef"),
    "lastRunCost": status.get("lastRunCost"),
    "lastRunDurationSecs": status.get("lastRunDurationSecs"),
    "runCount": status.get("runCount"),
}
missing = [name for name, value in required.items() if value in (None, "", 0)]
if missing:
    raise SystemExit(f"missing task status fields: {missing}")
if status.get("runCount", 0) < 2:
    raise SystemExit("expected runCount >= 2, got %s" % status.get("runCount"))
print("==> Task status fields verified")
' <<<"$TASK_JSON"

echo "==> Verifying Agent status fields..."
AGENT_JSON="$(kubectl get agent echo-agent -o json)"
python3 -c '
import json
import sys

agent = json.load(sys.stdin)
status = agent.get("status", {})
token_usage = status.get("tokenUsage") or {}
if token_usage.get("totalTokens", 0) <= 0:
    raise SystemExit("agent status is missing tokenUsage.totalTokens")
if token_usage.get("totalCostUsd", 0) <= 0:
    raise SystemExit("agent status is missing tokenUsage.totalCostUsd")
budget_status = status.get("budgetStatus")
if budget_status not in {"ok", "exceeded"}:
    raise SystemExit(f"unexpected budgetStatus: {budget_status!r}")
print("==> Agent status fields verified")
' <<<"$AGENT_JSON"

echo "==> Reading persisted history record from MinIO..."
HISTORY_REF="$(kubectl get agenttask echo-test-task -o jsonpath='{.status.historyRef}')"
if [[ -z "$HISTORY_REF" ]]; then
    fail "historyRef was empty"
fi
HISTORY_LISTING="$(minio_exec "mc ls local/${MINIO_BUCKET}/${HISTORY_REF}")"
HISTORY_FILE="$(python3 -c '
import re
import sys

candidates = []
for line in sys.stdin:
    parts = line.strip().split()
    if not parts:
        continue
    name = parts[-1].rstrip("/")
    match = re.match(r"(?P<attempt>\d+)-(?P<epoch>\d+)\.jsonl$", name)
    if match:
        candidates.append(
            (int(match.group("epoch")), int(match.group("attempt")), name)
        )

if not candidates:
    raise SystemExit(1)

print(max(candidates)[2])
' <<<"$HISTORY_LISTING")" || fail "failed to determine latest history object under ${HISTORY_REF}"
if [[ -z "$HISTORY_FILE" ]]; then
    fail "no history object found under ${HISTORY_REF}"
fi
HISTORY_JSON="$(minio_exec "mc cat local/${MINIO_BUCKET}/${HISTORY_REF}${HISTORY_FILE}")"
python3 -c '
import json
import sys

record = json.load(sys.stdin)
entries = record.get("entries", [])
if not entries:
    raise SystemExit("history record has no entries")
if not any((entry.get("type") or "").lower() == "summary" for entry in entries):
    raise SystemExit("history record is missing a Summary entry")
budget = record.get("budgetSnapshot")
if not budget:
    raise SystemExit("history record is missing budgetSnapshot")
if budget.get("tokensUsed", 0) <= 0:
    raise SystemExit("budgetSnapshot.tokensUsed is empty")
if budget.get("costUsedUsd", 0) <= 0:
    raise SystemExit("budgetSnapshot.costUsedUsd is empty")
print("==> Persisted history record verified")
' <<<"$HISTORY_JSON"

echo ""
echo "========================================="
echo "  E2E test passed!"
echo "========================================="
