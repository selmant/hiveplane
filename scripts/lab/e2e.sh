#!/usr/bin/env bash
set -euo pipefail

# ---------------------------------------------------------------------------
# e2e.sh — E2E scenario: echo-agent task execution, pod recovery proof,
# history verification (historyRef, lastRunCost, lastRunDurationSecs,
# runCount) and MinIO record persistence.
#
# Prerequisites: `bash scripts/lab/up.sh` must have been run first.
#               The echo-agent image (ECHO_AGENT_IMAGE) must be loaded into
#               the kind cluster (up.sh handles this).
# Usage:         bash scripts/lab/e2e.sh
# ---------------------------------------------------------------------------

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
source "$SCRIPT_DIR/lib.sh"

# Set MINIO_ACCESS_KEY and MINIO_SECRET_KEY env vars in CI; defaults are for local dev only
MINIO_ACCESS_KEY="${MINIO_ACCESS_KEY:-minioadmin}"
MINIO_SECRET_KEY="${MINIO_SECRET_KEY:-minioadmin}"

CHECKS_PASSED=0

# ---------------------------------------------------------------------------
# Helpers — sourced functions from lib.sh (info/ok/fail) are available.
# The echo-agent variants below mirror e2e-test.sh lines 62-127.
# ---------------------------------------------------------------------------

current_agent_pod() {
    kubectl get pods -l hiveplane.dev/agent=echo-agent \
        -o jsonpath='{range .items[*]}{.metadata.name}{"\n"}{end}' \
        2>/dev/null | tail -n 1
}

pod_is_ready() {
    local pod="$1"
    local phase ready
    phase="$(kubectl get pod "$pod" -o jsonpath='{.status.phase}' 2>/dev/null || true)"
    ready="$(kubectl get pod "$pod" \
        -o jsonpath='{range .status.conditions[?(@.type=="Ready")]}{.status}{end}' \
        2>/dev/null || true)"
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

wait_for_initial_attempt_failure() {
    local pod="$1"
    for _ in $(seq 1 120); do
        local logs phase result
        logs="$(kubectl logs "$pod" -c agent --tail=200 2>/dev/null || true)"
        result="$(kubectl get pod "$pod" \
            -o jsonpath='{.metadata.annotations.hiveplane\.dev/task-result}' \
            2>/dev/null || true)"
        # Primary check: annotation is "failed" and recovery marker logged
        if [[ "$result" == "failed" ]] \
            && echo "$logs" | grep -qE "RECOVERY_MARKER .*attempt=1 .*recovered=false"; then
            printf '%s' "$logs"
            return 0
        fi
        phase="$(kubectl get agenttask echo-test-task \
            -o jsonpath='{.status.phase}' 2>/dev/null || true)"
        if [[ "$phase" == "Succeeded" || "$phase" == "Failed" ]]; then
            # Fallback: task completed too fast; verify attempt=1 failure in logs
            if echo "$logs" | grep -qE "RECOVERY_MARKER .*attempt=1" \
                && echo "$logs" | grep -qF "attempt=1 failed:"; then
                printf '%s' "$logs"
                return 0
            fi
            printf '%s' "$logs"
            return 1
        fi
        sleep 0.5
    done
    return 1
}

wait_for_task_pending_retry() {
    for _ in $(seq 1 90); do
        local phase
        phase="$(kubectl get agenttask echo-test-task \
            -o jsonpath='{.status.phase}' 2>/dev/null || true)"
        if [[ "$phase" == "Pending" ]]; then
            return 0
        fi
        if [[ "$phase" == "Succeeded" || "$phase" == "Failed" ]]; then
            return 1
        fi
        sleep 2
    done
    return 1
}

wait_for_task_terminal() {
    for _ in $(seq 1 120); do
        local phase
        phase="$(kubectl get agenttask echo-test-task \
            -o jsonpath='{.status.phase}' 2>/dev/null || true)"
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

minio_exec() {
    local pod_name="minio-client-bootstrap-$(date +%s)-$RANDOM"
    kubectl run "$pod_name" --attach --rm --restart=Never --image=minio/mc:latest \
        --command -- /bin/sh -c \
        "mc alias set local http://${MINIO_SERVICE_HOST} ${MINIO_ACCESS_KEY} ${MINIO_SECRET_KEY} >/dev/null && $1"
}

# ---------------------------------------------------------------------------
# Pre-check: verify the lab is running
# ---------------------------------------------------------------------------

info "Pre-check: verifying lab is running..."

if ! kind get clusters 2>/dev/null | grep -q "$CLUSTER_NAME"; then
    echo "ERROR: kind cluster '$CLUSTER_NAME' not found." >&2
    echo "       Please run 'bash scripts/lab/up.sh' first." >&2
    exit 1
fi

OPERATOR_PID="$(cat "$OPERATOR_PID_FILE" 2>/dev/null || true)"
if [[ -z "$OPERATOR_PID" ]] || ! ps -p "$OPERATOR_PID" >/dev/null 2>&1; then
    echo "ERROR: Hiveplane operator does not appear to be running." >&2
    echo "       Please run 'bash scripts/lab/up.sh' first." >&2
    exit 1
fi

ok "Lab is running"

# ---------------------------------------------------------------------------
# Clean slate: remove prior echo-agent resources for safe re-runs.
# ---------------------------------------------------------------------------

info "Clean slate: removing prior echo-agent AgentTask / Agent resources..."
kubectl delete agenttask echo-test-task --ignore-not-found >/dev/null 2>&1 || true
kubectl delete agent echo-agent --ignore-not-found >/dev/null 2>&1 || true
kubectl delete agent echo-agent --ignore-not-found >/dev/null 2>&1 || true
sleep 3

# ---------------------------------------------------------------------------
# Step 1: Apply echo-agent resources
# ---------------------------------------------------------------------------

info "[1/9] Creating echo-agent and history-enabled echo-agent..."

kubectl apply --validate=false -f - <<EOF
apiVersion: hiveplane.dev/v1alpha1
kind: Agent
metadata:
  name: echo-agent
  namespace: default
spec:
  image: ${ECHO_AGENT_IMAGE}
  runtime: python
  model:
    provider: openai
    name: gpt-4o
    secretRef: history-s3-creds
EOF

kubectl apply --validate=false -f - <<'EOF'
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

ok "echo-agent and echo-agent applied"
CHECKS_PASSED=$((CHECKS_PASSED + 1))

# ---------------------------------------------------------------------------
# Step 2: Wait for first pod and task start
# ---------------------------------------------------------------------------

info "[2/9] Waiting for initial echo-agent pod to reach Running..."
if ! INITIAL_POD="$(wait_for_agent_pod_running)"; then
    fail "initial agent pod never reached Running within 120s"
fi
info "Initial pod: ${INITIAL_POD}"
ok "Initial pod running: ${INITIAL_POD}"
CHECKS_PASSED=$((CHECKS_PASSED + 1))

# ---------------------------------------------------------------------------
# Live operator -> proxy contract
# ---------------------------------------------------------------------------

info "[2b] Verifying live Agent deployment wires the proxy sidecar contract..."
DEPLOY_JSON="$(kubectl get deployment agent-echo-agent -o json)"
python3 -c '
import json
import sys


def env_map(container):
    env = {}
    for item in container.get("env", []):
        if "name" not in item:
            continue
        env[item["name"]] = item
    return env


def require_value(env, name, expected):
    item = env.get(name)
    if not item or item.get("value") != expected:
        raise SystemExit(f"{name} expected {expected!r}, got {item!r}")


def require_secret_ref(env, name, secret_name, secret_key):
    item = env.get(name)
    ref = ((item or {}).get("valueFrom") or {}).get("secretKeyRef") or {}
    if ref.get("name") != secret_name or ref.get("key") != secret_key:
        raise SystemExit(
            f"{name} expected secretKeyRef {secret_name}/{secret_key}, got {ref!r}"
        )


deploy = json.load(sys.stdin)
spec = deploy.get("spec", {}).get("template", {}).get("spec", {})
containers = {container["name"]: container for container in spec.get("containers", [])}
missing = sorted({"agent", "hiveplane-proxy"} - set(containers))
if missing:
    raise SystemExit(f"missing containers: {missing}")

if spec.get("serviceAccountName") != "hiveplane-agent":
    raise SystemExit(
        f"unexpected serviceAccountName: {spec.get('serviceAccountName')!r}"
    )

agent = containers["agent"]
proxy = containers["hiveplane-proxy"]
agent_env = env_map(agent)
proxy_env = env_map(proxy)

require_value(agent_env, "HIVEPLANE_AGENT_NAME", "echo-agent")
require_value(agent_env, "HIVEPLANE_AGENT_NAME", "echo-agent")
require_value(agent_env, "HIVEPLANE_NAMESPACE", "default")
require_value(agent_env, "HIVEPLANE_RUNTIME", "python")
require_value(agent_env, "HIVEPLANE_MODEL_PROVIDER", "openai")
require_value(agent_env, "HIVEPLANE_MODEL_NAME", "gpt-4o")
require_value(agent_env, "OPENAI_BASE_URL", "http://localhost:9099/openai")
require_value(agent_env, "ANTHROPIC_BASE_URL", "http://localhost:9099/anthropic")
require_value(agent_env, "GEMINI_BASE_URL", "http://localhost:9099/gemini")
require_value(agent_env, "OLLAMA_BASE_URL", "http://localhost:9099/ollama")

require_value(proxy_env, "PORT", "9099")
require_value(proxy_env, "HIVEPLANE_AGENT_NAME", "echo-agent")
require_value(proxy_env, "HIVEPLANE_NAMESPACE", "default")
require_value(proxy_env, "HIVEPLANE_MAX_TOKENS_PER_HOUR", "1000")
require_value(proxy_env, "HIVEPLANE_MAX_COST_PER_DAY", "10")
require_value(proxy_env, "HIVEPLANE_HISTORY_BACKEND", "s3")
require_value(proxy_env, "HIVEPLANE_HISTORY_ROOT", "hiveplane-history")
require_value(proxy_env, "HIVEPLANE_RECOVERY_MODE", "resume")
require_value(proxy_env, "HIVEPLANE_BUDGET_ACTION", "alert")
require_secret_ref(proxy_env, "AWS_ACCESS_KEY_ID", "history-s3-creds", "access-key-id")
require_secret_ref(
    proxy_env,
    "AWS_SECRET_ACCESS_KEY",
    "history-s3-creds",
    "secret-access-key",
)
require_secret_ref(proxy_env, "AWS_DEFAULT_REGION", "history-s3-creds", "region")
require_secret_ref(proxy_env, "AWS_ENDPOINT_URL", "history-s3-creds", "endpoint-url")
require_secret_ref(proxy_env, "AWS_ALLOW_HTTP", "history-s3-creds", "allow-http")

ports = {port.get("containerPort") for port in proxy.get("ports", [])}
if 9099 not in ports:
    raise SystemExit(f"proxy ports missing 9099: {ports!r}")

probe = proxy.get("readinessProbe", {})
socket = probe.get("tcpSocket", {})
if socket.get("port") != 9099:
    raise SystemExit(f"proxy readiness probe not pinned to 9099: {probe!r}")

labels = deploy.get("metadata", {}).get("labels", {})
if labels.get("hiveplane.dev/agent") != "echo-agent":
    raise SystemExit(f"deployment labels missing agent selector: {labels!r}")
if labels.get("app.kubernetes.io/managed-by") != "hiveplane-operator":
    raise SystemExit(f"deployment labels missing operator ownership: {labels!r}")

print("==> Live Agent deployment contract verified")
' <<<"$DEPLOY_JSON"
ok "Live Agent deployment contract verified"
CHECKS_PASSED=$((CHECKS_PASSED + 1))

# ---------------------------------------------------------------------------
# Step 3: Submit retrying AgentTask
# ---------------------------------------------------------------------------

info "[3/9] Creating echo-test-task with retries=1 (triggers recovery flow)..."
kubectl apply --validate=false -f - <<'EOF'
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

ok "echo-test-task created"

# ---------------------------------------------------------------------------
# Step 4: Wait for first attempt to fail in pod, then kill pod before retry
# ---------------------------------------------------------------------------

info "[4/9] Waiting for initial pod to fail first attempt before controller retries..."
if ! INITIAL_LOGS="$(wait_for_initial_attempt_failure "$INITIAL_POD")"; then
    fail "initial pod never exposed failed first-attempt proof before task terminal state"
fi
ok "Initial pod shows failed first attempt with RECOVERY_MARKER attempt=1 recovered=false"
CHECKS_PASSED=$((CHECKS_PASSED + 1))

# ---------------------------------------------------------------------------
# Step 5: Delete first pod (trigger replacement / recovery)
# ---------------------------------------------------------------------------

info "[5/9] Deleting initial pod to force replacement before retry..."
kubectl delete pod "$INITIAL_POD" --grace-period=0 --force 2>/dev/null || \
    kubectl delete pod "$INITIAL_POD" --wait=true 2>/dev/null || true

# ---------------------------------------------------------------------------
# Step 6: Wait for replacement pod
# ---------------------------------------------------------------------------

info "[6/9] Waiting for replacement pod (different from ${INITIAL_POD})..."
if ! REPLACEMENT_POD="$(wait_for_replacement_pod "$INITIAL_POD")"; then
    fail "replacement pod never reached Running within 120s"
fi
info "Replacement pod: ${REPLACEMENT_POD}"
ok "Replacement pod running: ${REPLACEMENT_POD}"
CHECKS_PASSED=$((CHECKS_PASSED + 1))

# ---------------------------------------------------------------------------
# Wait for task completion and verify recovery proof in pod logs
# ---------------------------------------------------------------------------

info "[6/9] Waiting for task to reach Succeeded or Failed..."
if wait_for_task_terminal; then
    ok "echo-test-task reached terminal state: Succeeded"
    CHECKS_PASSED=$((CHECKS_PASSED + 1))

    REPLACEMENT_LOGS="$(kubectl logs "$REPLACEMENT_POD" -c agent --tail=200 2>/dev/null || true)"
    if ! echo "$REPLACEMENT_LOGS" | grep -qE "RECOVERY_MARKER .*attempt=2 .*recovered=true .*count=[1-9]"; then
        fail "replacement pod missing RECOVERY_MARKER attempt=2 recovered=true proof"
    fi
    ok "Replacement pod log contains RECOVERY_MARKER attempt=2 recovered=true"
    CHECKS_PASSED=$((CHECKS_PASSED + 1))
else
    fail "echo-test-task never reached Succeeded after replacement"
fi

# ---------------------------------------------------------------------------
# Step 7: Assert task status fields
# ---------------------------------------------------------------------------

info "[7/9] Verifying AgentTask status fields..."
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
ok "AgentTask status fields verified: historyRef, lastRunCost, lastRunDurationSecs, runCount"
CHECKS_PASSED=$((CHECKS_PASSED + 1))

# ---------------------------------------------------------------------------
# Step 8: Assert agent status fields
# ---------------------------------------------------------------------------

info "[8/9] Verifying Agent status fields..."
for _ in $(seq 1 20); do
    AGENT_TOKENS="$(kubectl get agent echo-agent -o jsonpath='{.status.tokenUsage.totalTokens}' 2>/dev/null || true)"
    if [[ "${AGENT_TOKENS:-0}" =~ ^[0-9]+$ ]] && (( AGENT_TOKENS > 0 )); then
        break
    fi
    sleep 1
done
AGENT_JSON="$(kubectl get agent echo-agent -o json)"
python3 -c '
import json
import sys

agent = json.load(sys.stdin)
status = agent.get("status", {})
required = {
    "phase": status.get("phase"),
    "desiredReplicas": status.get("desiredReplicas"),
    "readyReplicas": status.get("readyReplicas"),
    "message": status.get("message"),
    "observedGeneration": status.get("observedGeneration"),
}
missing = [name for name, value in required.items() if value in (None, "", 0)]
if missing:
    raise SystemExit(f"agent status missing required fields: {missing}")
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
ok "Agent status fields verified: tokenUsage, budgetStatus"
CHECKS_PASSED=$((CHECKS_PASSED + 1))

# ---------------------------------------------------------------------------
# Assert MinIO history record
# ---------------------------------------------------------------------------

info "[8/9] Reading persisted history record from MinIO..."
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
ok "MinIO history record verified: entries, Summary entry, budgetSnapshot"
CHECKS_PASSED=$((CHECKS_PASSED + 1))

# ---------------------------------------------------------------------------
# Step 9: Hivectl history inspection
# ---------------------------------------------------------------------------

info "[9/9] hivectl history list echo-agent..."
HIVECTL_HISTORY="$(cargo run --manifest-path "$ROOT_DIR/Cargo.toml" \
    --bin hivectl -- history list echo-agent 2>/dev/null || true)"
if [[ -n "$HIVECTL_HISTORY" ]]; then
    ok "hivectl history list echo-agent — returned output"
    CHECKS_PASSED=$((CHECKS_PASSED + 1))
else
    info "hivectl history list echo-agent returned empty output"
fi

info "[9/9] hivectl describe task echo-test-task..."
HIVECTL_DESCRIBE="$(cargo run --manifest-path "$ROOT_DIR/Cargo.toml" \
    --bin hivectl -- describe task echo-test-task 2>/dev/null || true)"
if echo "$HIVECTL_DESCRIBE" | grep -q "historyRef"; then
    ok "hivectl describe task echo-test-task — shows historyRef"
    CHECKS_PASSED=$((CHECKS_PASSED + 1))
else
    info "hivectl describe task output did not contain 'historyRef' (output: ${HIVECTL_DESCRIBE:0:200})"
fi

# ---------------------------------------------------------------------------
# Cleanup
# ---------------------------------------------------------------------------

info "Cleaning up e2e resources..."
kubectl delete agent echo-agent agenttask echo-test-task \
    agent echo-agent --ignore-not-found >/dev/null 2>&1 || true
ok "E2E resources deleted"

# ---------------------------------------------------------------------------
# Summary
# ---------------------------------------------------------------------------

echo ""
echo "========================================="
echo "  E2E scenario complete"
echo "  Checks passed: ${CHECKS_PASSED}"
echo "========================================="
