#!/usr/bin/env bash
set -euo pipefail

# ---------------------------------------------------------------------------
# Shared constants and helpers for the Hiveplane local lab.
# Sourced by up.sh and down.sh.
# ---------------------------------------------------------------------------

CLUSTER_NAME="hiveplane-lab"
ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
MINIO_SERVICE_HOST="minio.default.svc.cluster.local:9000"
MINIO_HOST_ENDPOINT="http://127.0.0.1:9000"
MINIO_BUCKET="hiveplane-history"
OPERATOR_LOG="/tmp/hiveplane-lab-operator.log"
OPERATOR_PID_FILE="/tmp/hiveplane-lab-operator.pid"
PORT_FORWARD_PID_FILE="/tmp/hiveplane-lab-port-forward.pid"
MINIO_PORT_FORWARD_LOG="/tmp/hiveplane-lab-minio-port-forward.log"
PROXY_IMAGE="ghcr.io/hiveplane/hiveplane-proxy:0.1.0"
ECHO_AGENT_IMAGE="ghcr.io/hiveplane/echo-agent:latest"

# ---------------------------------------------------------------------------
# Color helpers — print to stderr so they don't pollute stdout pipelines.
# ---------------------------------------------------------------------------

info() {
    echo -e "\033[1;34m==>\033[0m $*" >&2
}

ok() {
    echo -e "\033[1;32m  OK:\033[0m $*" >&2
}

fail() {
    echo -e "\033[1;31m FAIL:\033[0m $*" >&2
    exit 1
}

# ---------------------------------------------------------------------------
# wait_for_port_forward
# Polls 127.0.0.1:9000 with a Python socket check; up to 30 retries, 1s sleep.
# Extracted from e2e-test.sh lines 129-147.
# ---------------------------------------------------------------------------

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

# ---------------------------------------------------------------------------
# dump_debug
# Prints cluster/operator state to help troubleshoot failures.
# Extracted from e2e-test.sh lines 13-38.
# ---------------------------------------------------------------------------

dump_debug() {
    echo ""
    echo "==> Debug: AgentTask"
    kubectl get agenttask -o yaml 2>/dev/null || true
    echo ""
    echo "==> Debug: Agent"
    kubectl get agent -o yaml 2>/dev/null || true
    echo ""
    echo "==> Debug: Pods"
    kubectl get pods -o wide 2>/dev/null || true
    echo ""
    echo "==> Debug: Recent agent pod logs"
    for pod in $(kubectl get pods -l hiveplane.dev/agent -o jsonpath='{range .items[*]}{.metadata.name}{"\n"}{end}' 2>/dev/null || true); do
        echo "-- describe: ${pod}"
        kubectl describe pod "$pod" 2>/dev/null || true
        echo "-- logs: ${pod} (agent)"
        kubectl logs "$pod" -c agent --tail=80 2>/dev/null || true
        echo "-- logs: ${pod} (proxy)"
        kubectl logs "$pod" -c hiveplane-proxy --tail=80 2>/dev/null || true
    done
    echo ""
    echo "==> Debug: Operator log tail"
    tail -n 80 "$OPERATOR_LOG" 2>/dev/null || true
}
