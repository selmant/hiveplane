#!/usr/bin/env bash
set -euo pipefail

CLUSTER_NAME="hiveplane-test"
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
ROOT_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"

cleanup() {
    echo "==> Stopping operator..."
    if [[ -n "${OPERATOR_PID:-}" ]]; then
        kill "$OPERATOR_PID" 2>/dev/null || true
        wait "$OPERATOR_PID" 2>/dev/null || true
    fi
    echo "==> Deleting kind cluster..."
    kind delete cluster --name "$CLUSTER_NAME" 2>/dev/null || true
}
trap cleanup EXIT

echo "==> Creating kind cluster '$CLUSTER_NAME'..."
kind create cluster --name "$CLUSTER_NAME" --wait 60s

echo "==> Building project..."
cargo build --manifest-path "$ROOT_DIR/Cargo.toml" 2>&1

echo "==> Generating and installing CRDs..."
cargo run --manifest-path "$ROOT_DIR/Cargo.toml" --bin crdgen | kubectl apply -f -

echo "==> Waiting for CRDs to be established..."
for crd in agents.hiveplane.dev agenttasks.hiveplane.dev; do
    kubectl wait --for=condition=Established "crd/$crd" --timeout=30s
done

echo "==> CRDs installed:"
kubectl get crds | grep hiveplane

echo "==> Starting operator in background..."
RUST_LOG=info,kube=warn cargo run --manifest-path "$ROOT_DIR/Cargo.toml" --bin hiveplane-operator &
OPERATOR_PID=$!
sleep 3

# Check operator is still running
if ! kill -0 "$OPERATOR_PID" 2>/dev/null; then
    echo "FAIL: operator exited unexpectedly"
    exit 1
fi
echo "==> Operator running (PID $OPERATOR_PID)"

echo ""
echo "========================================="
echo "  Test 1: Create Agent"
echo "========================================="
kubectl apply -f "$ROOT_DIR/examples/simple-agent.yaml"
sleep 3

echo "==> Agents:"
kubectl get agents -o wide
echo ""
echo "==> Agent status:"
kubectl get agent research-agent -o jsonpath='{.status}' | python3 -m json.tool 2>/dev/null || kubectl get agent research-agent -o yaml

AGENT_PHASE=$(kubectl get agent research-agent -o jsonpath='{.status.phase}' 2>/dev/null || echo "")
if [[ -n "$AGENT_PHASE" && "$AGENT_PHASE" != "Error" ]]; then
    echo "PASS: Agent phase is $AGENT_PHASE"
else
    echo "FAIL: Agent phase is '$AGENT_PHASE', expected non-empty non-Error"
    exit 1
fi

echo ""
echo "========================================="
echo "  Test 2: Agent creates Deployment"
echo "========================================="
echo "==> Agents:"
kubectl get agents -o wide
sleep 5

echo "==> Deployments created by agent controller:"
kubectl get deployments -l app.kubernetes.io/managed-by=hiveplane-operator -o wide

DEPLOY_EXISTS=$(kubectl get deployment agent-research-agent -o name 2>/dev/null || echo "")
if [[ -n "$DEPLOY_EXISTS" ]]; then
    echo "PASS: Deployment 'agent-research-agent' created"
else
    echo "FAIL: Deployment 'agent-research-agent' not found"
    exit 1
fi

echo "==> Verifying live proxy sidecar contract for research-agent..."
DEPLOY_JSON="$(kubectl get deployment agent-research-agent -o json)"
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

require_value(agent_env, "HIVEPLANE_AGENT_NAME", "research-agent")
require_value(agent_env, "HIVEPLANE_NAMESPACE", "default")
require_value(agent_env, "HIVEPLANE_RUNTIME", "python")
require_value(agent_env, "OPENAI_BASE_URL", "http://localhost:9099/openai")
require_value(agent_env, "ANTHROPIC_BASE_URL", "http://localhost:9099/anthropic")
require_value(agent_env, "GEMINI_BASE_URL", "http://localhost:9099/gemini")
require_value(agent_env, "OLLAMA_BASE_URL", "http://localhost:9099/ollama")

require_value(proxy_env, "PORT", "9099")
require_value(proxy_env, "HIVEPLANE_AGENT_NAME", "research-agent")
require_value(proxy_env, "HIVEPLANE_NAMESPACE", "default")
if "HIVEPLANE_HISTORY_BACKEND" in proxy_env:
    raise SystemExit("unexpected history env wiring on non-history agent")
if "HIVEPLANE_BUDGET_ACTION" in proxy_env:
    raise SystemExit("unexpected budget env wiring on non-budget agent")

ports = {port.get("containerPort") for port in proxy.get("ports", [])}
if 9099 not in ports:
    raise SystemExit(f"proxy ports missing 9099: {ports!r}")

probe = proxy.get("readinessProbe", {})
socket = probe.get("tcpSocket", {})
if socket.get("port") != 9099:
    raise SystemExit(f"proxy readiness probe not pinned to 9099: {probe!r}")

mounts = proxy.get("volumeMounts", [])
mount = next((item for item in mounts if item.get("mountPath") == "/etc/hiveplane/secrets"), None)
if not mount or mount.get("readOnly") is not True:
    raise SystemExit(f"proxy secret mount missing or not read-only: {mount!r}")

volumes = spec.get("volumes", [])
volume = next((item for item in volumes if item.get("name") == "llm-api-keys"), None)
secret = (volume or {}).get("secret") or {}
if secret.get("secretName") != "openai-credentials":
    raise SystemExit(f"proxy secret volume not wired to openai-credentials: {volume!r}")

print("==> Live proxy sidecar contract verified")
' <<<"$DEPLOY_JSON"

echo ""
echo "========================================="
echo "  Test 3: AgentTask lifecycle"
echo "========================================="
echo "==> AgentTasks:"
kubectl get agenttasks -o wide
sleep 3
TASK_PHASE=$(kubectl get agenttask research-task-001 -o jsonpath='{.status.phase}' 2>/dev/null || echo "")
echo "==> Task phase: $TASK_PHASE"

echo ""
echo "========================================="
echo "  Test 4: NetworkPolicy (sandbox)"
echo "========================================="
NETPOL=$(kubectl get networkpolicy -l app.kubernetes.io/managed-by=hiveplane-operator -o name 2>/dev/null || echo "")
if [[ -n "$NETPOL" ]]; then
    echo "PASS: NetworkPolicy created for sandboxed agent"
    kubectl get networkpolicy -o wide
else
    echo "INFO: No NetworkPolicy found (agent may not have sandbox enabled)"
    kubectl get networkpolicy -o wide 2>/dev/null || true
fi

echo ""
echo "========================================="
echo "  Test 5: Invalid Agent (validation)"
echo "========================================="
cat <<'EOF' | kubectl apply -f -
apiVersion: hiveplane.dev/v1alpha1
kind: Agent
metadata:
  name: invalid-agent
  namespace: default
spec:
  template:
    image: ""
    runtime: python
EOF
sleep 3

INVALID_PHASE=$(kubectl get agent invalid-agent -o jsonpath='{.status.phase}' 2>/dev/null || echo "")
if [[ "$INVALID_PHASE" == "Error" ]]; then
    echo "PASS: Invalid agent correctly detected (phase=Error)"
else
    echo "FAIL: Invalid agent phase is '$INVALID_PHASE', expected 'Error'"
fi

echo ""
echo "========================================="
echo "  All tests complete!"
echo "========================================="
echo ""
echo "==> Final state:"
kubectl get agents,agenttasks -o wide
