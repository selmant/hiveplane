#!/usr/bin/env bash
set -euo pipefail

# shellcheck source=lib.sh
source "$(cd "$(dirname "$0")" && pwd)/lib.sh"

stop_and_remove_postgres() {
    if ! command -v docker >/dev/null 2>&1; then
        warn "docker not found; skipping Postgres container cleanup"
        return 0
    fi

    if docker ps --format '{{.Names}}' | grep -q "^${DEMO_POSTGRES_CONTAINER}$"; then
        docker stop "$DEMO_POSTGRES_CONTAINER" >/dev/null || true
        ok "Postgres container stopped (${DEMO_POSTGRES_CONTAINER})"
    else
        ok "Postgres container was not running (${DEMO_POSTGRES_CONTAINER})"
    fi

    if docker ps -a --format '{{.Names}}' | grep -q "^${DEMO_POSTGRES_CONTAINER}$"; then
        docker rm "$DEMO_POSTGRES_CONTAINER" >/dev/null || true
        ok "Postgres container removed (${DEMO_POSTGRES_CONTAINER})"
    else
        ok "No Postgres container to remove (${DEMO_POSTGRES_CONTAINER})"
    fi
}

ensure_demo_paths

info "Step 1: stop hosted API"
stop_and_remove_docker_container "$DEMO_API_CONTAINER" "Hosted API"
stop_tracked_process "$DEMO_API_PID_FILE" "Hosted API"

info "Step 2: stop workspace UI"
stop_tracked_process "$DEMO_WEB_PID_FILE" "Workspace UI"

info "Step 3: stop and remove demo Postgres"
stop_and_remove_postgres

info "Step 4: stop local lab runtime"
if bash "$DEMO_ROOT_DIR/scripts/lab/down.sh"; then
    ok "Lab teardown completed"
else
    warn "scripts/lab/down.sh reported an error; continuing demo teardown"
fi

cleanup_demo_scratch

echo ""
echo "========================================="
echo "  Hiveplane Demo Stack is DOWN"
echo "========================================="
info "API log: ${DEMO_API_LOG}"
info "Web log: ${DEMO_WEB_LOG}"
echo ""
