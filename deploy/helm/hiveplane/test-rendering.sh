#!/usr/bin/env bash
# Smoke tests for the namespace-scoped operator install model.
# Asserts the headline RBAC invariants from the design spec.
set -euo pipefail

cd "$(dirname "$0")"

fail() {
  echo "FAIL: $*" >&2
  exit 1
}

echo "--- both gates off: zero ClusterRoles, zero ClusterRoleBindings"
GATES_OFF=$(helm template hp . \
  --set ctrl.workloadIdentity.enabled=false \
  --set webhook.caBundle.selfManaged=false)
CR_COUNT=$(echo "$GATES_OFF" | grep -cE '^kind: ClusterRole$' || true)
CRB_COUNT=$(echo "$GATES_OFF" | grep -cE '^kind: ClusterRoleBinding$' || true)
[ "$CR_COUNT" -eq 0 ] || fail "expected 0 ClusterRoles, got $CR_COUNT"
[ "$CRB_COUNT" -eq 0 ] || fail "expected 0 ClusterRoleBindings, got $CRB_COUNT"

echo "--- watchNamespaces=tenant-a,tenant-b,tenant-c renders >=3 tenant Roles + bindings"
THREE_NS=$(helm template hp . --set watchNamespaces='{tenant-a,tenant-b,tenant-c}')
TENANT_ROLES=$(echo "$THREE_NS" | grep -cE '^  name: hiveplane-operator-tenant$' || true)
# Expect 6 lines: 3 Roles + 3 RoleBindings, each emitting one matching name line.
[ "$TENANT_ROLES" -ge 6 ] || fail "expected >=6 hiveplane-operator-tenant name lines, got $TENANT_ROLES"

echo "--- system Role + RoleBinding rendered in release namespace"
SYS=$(helm template hp . | grep -cE '^  name: hiveplane-operator-system$' || true)
[ "$SYS" -ge 2 ] || fail "expected system Role + RoleBinding (>=2 name matches), got $SYS"

echo "--- webhook.caBundle.selfManaged=true adds exactly one ClusterRole resourceNames=[hiveplane-operator]"
SELF_MANAGED=$(helm template hp . \
  --set ctrl.workloadIdentity.enabled=false \
  --set webhook.caBundle.selfManaged=true)
SM_CR_COUNT=$(echo "$SELF_MANAGED" | grep -cE '^kind: ClusterRole$' || true)
[ "$SM_CR_COUNT" -eq 1 ] || fail "expected exactly 1 ClusterRole with selfManaged=true, got $SM_CR_COUNT"
echo "$SELF_MANAGED" | awk '/^kind: ClusterRole$/,/^---$/' | grep -q 'validatingwebhookconfigurations' \
  || fail "expected webhook ClusterRole to grant validatingwebhookconfigurations"
echo "$SELF_MANAGED" | awk '/^kind: ClusterRole$/,/^---$/' | grep -q '"hiveplane-operator"' \
  || fail "expected resourceNames=hiveplane-operator on the webhook ClusterRole"

echo "--- no secrets rule in any rendered tenant Role"
ALL=$(helm template hp . --set watchNamespaces='{a,b}')
# Extract just the tenant-role.yaml blocks
TENANT_BLOCKS=$(echo "$ALL" | awk '/Source: hiveplane\/templates\/tenant-role.yaml/{flag=1} /^---$/{flag=0} flag')
if echo "$TENANT_BLOCKS" | grep -qE '"secrets"'; then
  fail "tenant Role contains a secrets rule"
fi

echo "--- webhook namespaceSelector matches hiveplane.dev/watched=true"
helm template hp . --show-only templates/validatingwebhookconfiguration.yaml \
  | grep -q 'hiveplane.dev/watched: "true"' \
  || fail "expected webhook namespaceSelector matching hiveplane.dev/watched=true"

echo "--- WATCH_NAMESPACES env value comma-joins the chart-declared list"
helm template hp . --set watchNamespaces='{x,y}' --show-only templates/deployment.yaml \
  | grep -q 'value: "x,y"' \
  || fail "expected WATCH_NAMESPACES env value to be \"x,y\""

echo "all chart assertions passed"
