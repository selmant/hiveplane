#!/usr/bin/env bash
set -euo pipefail

# shellcheck source=lib.sh
source "$(cd "$(dirname "$0")" && pwd)/lib.sh"

ACTIVE_NAMESPACE=""

on_error() {
    dump_demo_diagnostics "$ACTIVE_NAMESPACE"
}

trap on_error ERR

ensure_demo_paths

for cmd in jq tar curl; do
    require_command "$cmd"
done

info "Step 1: ensure the demo stack is seeded"
bash "$DEMO_ROOT_DIR/scripts/demo/seed.sh"

info "Step 2: verify the current owner session"
current_owner_session_ok || fail "current owner session check failed"
jq -e --arg email "$DEMO_OWNER_EMAIL" '.email == $email' "$DEMO_LAST_SESSION_JSON" >/dev/null \
    || fail "current session did not match ${DEMO_OWNER_EMAIL}"
ok "Current owner session is healthy"

info "Step 3: verify bootstrap metadata and bundle download routes"
reset_demo_bundle_state
request_bootstrap_bundle_metadata
download_bootstrap_bundle
tar -tzf "$DEMO_BUNDLE_ARCHIVE" >/dev/null

ACTIVE_NAMESPACE="$(jq -er '.namespace' "$DEMO_BUNDLE_METADATA_JSON")"
RELEASE_NAME="$(jq -er '.helm_release_name' "$DEMO_BUNDLE_METADATA_JSON")"
EXPECTED_CLUSTER_NAME="$(jq -er '.cluster_name' "$DEMO_BUNDLE_METADATA_JSON")"

jq -e '
    .cluster_id and
    .archive_name and
    .download_path and
    .values_file_name and
    .chart_directory
' "$DEMO_BUNDLE_METADATA_JSON" >/dev/null || fail "bootstrap metadata was incomplete"
ok "Bootstrap metadata and bundle download look valid"

info "Step 4: verify the owner-visible current cluster route"
wait_for_current_cluster_healthy "$EXPECTED_CLUSTER_NAME" "$ACTIVE_NAMESPACE" "$RELEASE_NAME" 30 2 \
    || fail "current cluster route never reached healthy state"
ok "Current cluster route is healthy"

info "Step 5: verify hosted API and workspace UI reachability"
wait_for_http "${DEMO_API_BASE_URL}/healthz" 30 1 || fail "hosted API /healthz is unavailable"
wait_for_http "${DEMO_API_BASE_URL}/readyz" 30 1 || fail "hosted API /readyz is unavailable"
wait_for_http "$DEMO_WEB_URL" 30 1 || fail "workspace UI root is unavailable"
ok "Hosted API and workspace UI are reachable"

echo ""
echo "========================================="
echo "  Hosted Demo Smoke Passed"
echo "========================================="
info "Session:       ${DEMO_OWNER_EMAIL}"
info "Namespace:     ${ACTIVE_NAMESPACE}"
info "Release:       ${RELEASE_NAME}"
info "Cluster route: ${DEMO_API_BASE_URL}/v1/clusters/current"
info "UI URL:        ${DEMO_WEB_URL}"
echo ""
