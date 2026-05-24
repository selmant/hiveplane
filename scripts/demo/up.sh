#!/usr/bin/env bash
set -euo pipefail

# shellcheck source=lib.sh
source "$(cd "$(dirname "$0")" && pwd)/lib.sh"

start_or_reuse_postgres() {
    if ! command -v docker >/dev/null 2>&1; then
        fail "docker is required for demo Postgres"
    fi

    local container_exists="false"
    local container_running="false"

    if docker ps -a --format '{{.Names}}' | grep -q "^${DEMO_POSTGRES_CONTAINER}$"; then
        container_exists="true"
    fi
    if docker ps --format '{{.Names}}' | grep -q "^${DEMO_POSTGRES_CONTAINER}$"; then
        container_running="true"
    fi

    if [[ "$container_running" == "true" ]]; then
        ok "Postgres container '${DEMO_POSTGRES_CONTAINER}' already running"
    elif [[ "$container_exists" == "true" ]]; then
        info "Starting existing Postgres container '${DEMO_POSTGRES_CONTAINER}'..."
        docker start "$DEMO_POSTGRES_CONTAINER" >/dev/null
        ok "Postgres container started"
    else
        info "Creating Postgres container '${DEMO_POSTGRES_CONTAINER}'..."
        docker run -d \
            --name "$DEMO_POSTGRES_CONTAINER" \
            --publish "${DEMO_POSTGRES_HOST}:${DEMO_POSTGRES_PORT}:5432" \
            --env POSTGRES_USER="${DEMO_POSTGRES_USER}" \
            --env POSTGRES_PASSWORD="${DEMO_POSTGRES_PASSWORD}" \
            --env POSTGRES_DB="${DEMO_POSTGRES_DB}" \
            "$DEMO_POSTGRES_IMAGE" >/dev/null
        ok "Postgres container created"
    fi

    wait_for_tcp_port "$DEMO_POSTGRES_HOST" "$DEMO_POSTGRES_PORT" 60 1 \
        || fail "Postgres TCP port never became reachable (${DEMO_POSTGRES_HOST}:${DEMO_POSTGRES_PORT})"

    for _ in $(seq 1 60); do
        if docker exec "$DEMO_POSTGRES_CONTAINER" pg_isready \
            -U "$DEMO_POSTGRES_USER" \
            -d "$DEMO_POSTGRES_DB" >/dev/null 2>&1; then
            ok "Postgres is ready (${DEMO_POSTGRES_HOST}:${DEMO_POSTGRES_PORT})"
            return 0
        fi
        sleep 1
    done

    fail "Postgres never reported readiness via pg_isready"
}

ensure_postgres_on_kind_network() {
    if ! docker network inspect "$DEMO_DOCKER_NETWORK" >/dev/null 2>&1; then
        fail "docker network '${DEMO_DOCKER_NETWORK}' is not available"
    fi

    ensure_container_on_network "$DEMO_POSTGRES_CONTAINER" "$DEMO_DOCKER_NETWORK"
}

build_demo_api_image() {
    info "Building hosted API image ${DEMO_API_IMAGE}..."
    docker build -t "$DEMO_API_IMAGE" -f "$DEMO_API_DOCKERFILE" "$DEMO_ROOT_DIR"
    ok "Hosted API image ready (${DEMO_API_IMAGE})"
}

start_or_reuse_api() {
    if docker_container_running "$DEMO_API_CONTAINER"; then
        ok "Hosted API already running (${DEMO_API_CONTAINER})"
    else
        if docker_container_exists "$DEMO_API_CONTAINER"; then
            stop_and_remove_docker_container "$DEMO_API_CONTAINER" "Hosted API"
        fi
        assert_port_available "$DEMO_API_HOST" "$DEMO_API_PORT" "Hosted API"
        ensure_postgres_on_kind_network
        build_demo_api_image
        info "Starting hosted API container..."
        docker run -d \
            --name "$DEMO_API_CONTAINER" \
            --network "$DEMO_DOCKER_NETWORK" \
            --ip "$(kind_reserved_ipv4 "$DEMO_API_NETWORK_IP_OFFSET")" \
            --publish "${DEMO_API_HOST}:${DEMO_API_PORT}:8080" \
            --env DATABASE_URL="postgres://${DEMO_POSTGRES_USER}:${DEMO_POSTGRES_PASSWORD}@${DEMO_POSTGRES_CONTAINER}:5432/${DEMO_POSTGRES_DB}" \
            --env HIVEPLANE_LOCAL_DEV=true \
            --env HIVEPLANE_API_BIND_HOST="${DEMO_API_BIND_HOST}" \
            --env HIVEPLANE_API_BIND_PORT="$DEMO_API_PORT" \
            --env HIVEPLANE_PUBLIC_API_BASE_URL="$(kind_control_plane_api_base_url)" \
            --env HIVEPLANE_SESSION_COOKIE_SECURE=false \
            --env HIVEPLANE_BOOTSTRAP_CHART_PATH="/app/deploy/helm/hiveplane" \
            --env RUST_LOG=info \
            "$DEMO_API_IMAGE" >/dev/null
        ok "Hosted API started (${DEMO_API_CONTAINER})"
    fi

    wait_for_http "${DEMO_API_BASE_URL}/healthz" 90 1 \
        || fail "Hosted API /healthz never became ready"
    wait_for_http "${DEMO_API_BASE_URL}/readyz" 90 1 \
        || fail "Hosted API /readyz never became ready"
    ok "Hosted API readiness endpoints are healthy"
}

start_or_reuse_web() {
    if tracked_process_running "$DEMO_WEB_PID_FILE"; then
        ok "Workspace UI already running (PID $(read_pid_file "$DEMO_WEB_PID_FILE"))"
    elif adopt_listening_process "$DEMO_WEB_PORT" "$DEMO_WEB_PID_FILE" "Workspace UI" 'apps/hiveplane-web.*vite'; then
        :
    else
        assert_port_available "$DEMO_WEB_HOST" "$DEMO_WEB_PORT" "Workspace UI"
        info "Starting workspace UI dev server..."
        (
            cd "$DEMO_ROOT_DIR"
            nohup npm --prefix apps/hiveplane-web run dev -- --host "$DEMO_WEB_HOST" --port "$DEMO_WEB_PORT" \
                >"$DEMO_WEB_LOG" 2>&1 < /dev/null &
            echo $! >"$DEMO_WEB_PID_FILE"
        )
        sleep 2
        tracked_process_running "$DEMO_WEB_PID_FILE" || fail "Workspace UI crashed at startup — see $DEMO_WEB_LOG"
        ok "Workspace UI started (PID $(read_pid_file "$DEMO_WEB_PID_FILE"))"
    fi

    wait_for_tcp_port "$DEMO_WEB_HOST" "$DEMO_WEB_PORT" 90 1 \
        || fail "Workspace UI port never became reachable (${DEMO_WEB_HOST}:${DEMO_WEB_PORT})"
    wait_for_http "$DEMO_WEB_URL" 90 1 \
        || fail "Workspace UI HTTP endpoint never became ready (${DEMO_WEB_URL})"
    ok "Workspace UI is reachable at ${DEMO_WEB_URL}"
}

stop_demo_processes_for_lab_restart() {
    if tracked_process_running "$DEMO_WEB_PID_FILE" \
        || adopt_listening_process "$DEMO_WEB_PORT" "$DEMO_WEB_PID_FILE" "Workspace UI" 'apps/hiveplane-web.*vite'; then
        info "Stopping workspace UI before rerunning lab bootstrap"
        stop_tracked_process "$DEMO_WEB_PID_FILE" "Workspace UI"
    fi

    if tracked_process_running "$DEMO_API_PID_FILE" \
        || adopt_listening_process "$DEMO_API_PORT" "$DEMO_API_PID_FILE" "Hosted API" 'hiveplane-api'; then
        info "Stopping legacy hosted API process before rerunning lab bootstrap"
        stop_tracked_process "$DEMO_API_PID_FILE" "Hosted API"
    fi

    if docker_container_exists "$DEMO_API_CONTAINER"; then
        info "Stopping hosted API before rerunning lab bootstrap"
        stop_and_remove_docker_container "$DEMO_API_CONTAINER" "Hosted API"
    fi
}

ensure_demo_paths

info "Step 1: local Postgres"
start_or_reuse_postgres

stop_demo_processes_for_lab_restart

info "Step 2: local lab runtime"
bash "$DEMO_ROOT_DIR/scripts/lab/up.sh"
stop_lab_operator_for_demo
ensure_postgres_on_kind_network

info "Step 3: hosted API"
start_or_reuse_api

info "Step 4: workspace UI"
start_or_reuse_web

echo ""
echo "========================================="
echo "  Hiveplane Demo Stack is UP"
echo "========================================="
info "Postgres:     ${DEMO_POSTGRES_HOST}:${DEMO_POSTGRES_PORT} (${DEMO_POSTGRES_CONTAINER})"
info "API URL:      ${DEMO_API_BASE_URL}"
info "Cluster URL:  $(kind_control_plane_api_base_url)"
info "Web URL:      ${DEMO_WEB_URL}"
info "API container: ${DEMO_API_CONTAINER} ($(container_network_ip "$DEMO_API_CONTAINER" "$DEMO_DOCKER_NETWORK" || echo 'unavailable'))"
info "Web PID/log:  $(read_pid_file "$DEMO_WEB_PID_FILE" || echo 'unknown') / ${DEMO_WEB_LOG}"
info "Cluster operator install: run bash scripts/demo/seed.sh"
echo ""
info "To stop the demo stack:"
info "  bash scripts/demo/down.sh"
echo ""
