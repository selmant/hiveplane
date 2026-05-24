#!/usr/bin/env bash
set -euo pipefail

# shellcheck source=lib.sh
source "$(cd "$(dirname "$0")" && pwd)/lib.sh"

# ---------------------------------------------------------------------------
# Hiveplane local lab teardown.
#
# Usage:  bash scripts/lab/down.sh
#
# Stops the operator and MinIO port-forward (via PID files), deletes the
# kind cluster, and removes temporary log files.
#
# After this script completes:
#   kind get clusters   # should NOT show hiveplane-lab
# ---------------------------------------------------------------------------

# ---------------------------------------------------------------------------
# Step 1 — Kill operator
# ---------------------------------------------------------------------------

info "Step 1: stopping operator"
if [[ -f "$OPERATOR_PID_FILE" ]]; then
    _op_pid="$(cat "$OPERATOR_PID_FILE")"
    if kill -0 "$_op_pid" 2>/dev/null; then
        kill "$_op_pid" 2>/dev/null || true
        wait "$_op_pid" 2>/dev/null || true
        ok "Operator (PID $_op_pid) stopped"
    else
        ok "Operator PID file found but process was not running"
    fi
    rm -f "$OPERATOR_PID_FILE"
else
    ok "No operator PID file — operator was not started by this lab"
fi

# ---------------------------------------------------------------------------
# Step 2 — Kill port-forward
# ---------------------------------------------------------------------------

info "Step 2: stopping MinIO port-forward"
if [[ -f "$PORT_FORWARD_PID_FILE" ]]; then
    _pf_pid="$(cat "$PORT_FORWARD_PID_FILE")"
    if kill -0 "$_pf_pid" 2>/dev/null; then
        kill "$_pf_pid" 2>/dev/null || true
        ok "Port-forward (PID $_pf_pid) stopped"
    else
        ok "Port-forward PID file found but process was not running"
    fi
    rm -f "$PORT_FORWARD_PID_FILE"
else
    ok "No port-forward PID file — port-forward was not started by this lab"
fi

# ---------------------------------------------------------------------------
# Step 3 — Delete kind cluster
# ---------------------------------------------------------------------------

info "Step 3: deleting kind cluster"
if kind delete cluster --name "$CLUSTER_NAME" 2>/dev/null; then
    ok "Lab cluster '${CLUSTER_NAME}' deleted"
else
    ok "Cluster '${CLUSTER_NAME}' was not running"
fi

# ---------------------------------------------------------------------------
# Step 4 — Clean up log files
# ---------------------------------------------------------------------------

info "Step 4: cleaning up log files"
rm -f "$OPERATOR_LOG" "$MINIO_PORT_FORWARD_LOG"
ok "Log files removed"

# ---------------------------------------------------------------------------
# Done
# ---------------------------------------------------------------------------

echo ""
echo "========================================="
echo "  Hiveplane Lab is DOWN"
echo "========================================="
info "To start the lab again:  bash scripts/lab/up.sh"
echo ""
