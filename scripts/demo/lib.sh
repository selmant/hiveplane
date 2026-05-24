#!/usr/bin/env bash
set -euo pipefail

# ---------------------------------------------------------------------------
# Shared constants and helpers for hosted demo orchestration.
# Sourced by scripts/demo/up.sh and scripts/demo/down.sh.
# ---------------------------------------------------------------------------

DEMO_ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
DEMO_TMP_ROOT="/tmp/hiveplane-demo"
DEMO_DOCKER_NETWORK="kind"

DEMO_CHART_ROOT="${DEMO_ROOT_DIR}/deploy/helm/hiveplane"
DEMO_POSTGRES_HOST="127.0.0.1"
DEMO_POSTGRES_PORT="55432"
DEMO_POSTGRES_CONTAINER="hiveplane-demo-postgres"
DEMO_POSTGRES_IMAGE="postgres:16-alpine"
DEMO_POSTGRES_USER="postgres"
DEMO_POSTGRES_PASSWORD="postgres"
DEMO_POSTGRES_DB="hiveplane"
DEMO_DATABASE_URL="postgres://${DEMO_POSTGRES_USER}:${DEMO_POSTGRES_PASSWORD}@${DEMO_POSTGRES_HOST}:${DEMO_POSTGRES_PORT}/${DEMO_POSTGRES_DB}"

DEMO_API_BIND_HOST="0.0.0.0"
DEMO_API_HOST="127.0.0.1"
DEMO_API_PORT="8080"
DEMO_API_BASE_URL="${API_PROTOCOL:-http}://${DEMO_API_HOST}:${DEMO_API_PORT}"
DEMO_API_CONTAINER="hiveplane-demo-api"
DEMO_API_IMAGE="hiveplane-demo-api:dev"
DEMO_API_DOCKERFILE="${DEMO_ROOT_DIR}/Dockerfile.api"
DEMO_API_NETWORK_IP_OFFSET="${DEMO_API_NETWORK_IP_OFFSET:-10}"

DEMO_WEB_HOST="127.0.0.1"
DEMO_WEB_PORT="4173"
DEMO_WEB_URL="${API_PROTOCOL:-http}://${DEMO_WEB_HOST}:${DEMO_WEB_PORT}"

DEMO_BUNDLE_NAMESPACE="${DEMO_BUNDLE_NAMESPACE:-hiveplane}"
DEMO_BUNDLE_RELEASE_NAME="${DEMO_BUNDLE_RELEASE_NAME:-hiveplane}"
DEMO_OWNER_DISPLAY_NAME="${DEMO_OWNER_DISPLAY_NAME:-Hiveplane Demo}"
DEMO_OWNER_SLUG="${DEMO_OWNER_SLUG:-hiveplane-demo}"
DEMO_OWNER_EMAIL="${DEMO_OWNER_EMAIL:-owner@demo.hiveplane.test}"
DEMO_OWNER_PASSWORD="${DEMO_OWNER_PASSWORD:-Demo@12345678}"
DEMO_OPERATOR_REGISTRY="$(awk '/^  registry:/ {gsub(/"/, ""); print $2; exit}' "${DEMO_CHART_ROOT}/values.yaml")"
DEMO_OPERATOR_IMAGE_REPOSITORY="$(awk '/^  repository:/ {gsub(/"/, ""); print $2; exit}' "${DEMO_CHART_ROOT}/values.yaml")"
DEMO_OPERATOR_IMAGE_TAG="$(awk -F'"' '/^appVersion:/ {print $2; exit}' "${DEMO_CHART_ROOT}/Chart.yaml")"
DEMO_OPERATOR_IMAGE="${DEMO_OPERATOR_REGISTRY}/${DEMO_OPERATOR_IMAGE_REPOSITORY}:${DEMO_OPERATOR_IMAGE_TAG}"

DEMO_API_PID_FILE="${DEMO_TMP_ROOT}/hiveplane-api.pid"
DEMO_WEB_PID_FILE="${DEMO_TMP_ROOT}/hiveplane-web.pid"
DEMO_API_LOG="${DEMO_TMP_ROOT}/hiveplane-api.log"
DEMO_WEB_LOG="${DEMO_TMP_ROOT}/hiveplane-web.log"
DEMO_COOKIE_JAR="${DEMO_TMP_ROOT}/owner-session.cookies"
DEMO_BUNDLE_ARCHIVE="${DEMO_TMP_ROOT}/bootstrap-bundle.tar.gz"
DEMO_BUNDLE_ROOT="${DEMO_TMP_ROOT}/bootstrap-bundle"
DEMO_BUNDLE_ROOT_FILE="${DEMO_TMP_ROOT}/bootstrap-bundle-root.txt"
DEMO_BUNDLE_METADATA_JSON="${DEMO_TMP_ROOT}/bootstrap-bundle-metadata.json"
DEMO_LAST_SIGNUP_JSON="${DEMO_TMP_ROOT}/last-signup.json"
DEMO_LAST_SESSION_JSON="${DEMO_TMP_ROOT}/last-session.json"
DEMO_LAST_CLUSTER_JSON="${DEMO_TMP_ROOT}/last-cluster-status.json"
DEMO_LAST_AGENT_JSON="${DEMO_TMP_ROOT}/last-agent.json"
DEMO_LAST_AGENTSET_JSON="${DEMO_TMP_ROOT}/last-agent.json"
DEMO_LAST_TASK_JSON="${DEMO_TMP_ROOT}/last-task.json"
DEMO_LAST_QUOTA_JSON="${DEMO_TMP_ROOT}/last-quota.json"
DEMO_LAST_HISTORY_JSON="${DEMO_TMP_ROOT}/last-task-history.json"
DEMO_LAST_RECENT_HISTORY_JSON="${DEMO_TMP_ROOT}/last-recent-task-history.json"
DEMO_LAST_AUDIT_JSON="${DEMO_TMP_ROOT}/last-audit-events.json"
DEMO_LAST_LLM_JSON="${DEMO_TMP_ROOT}/last-llm-catalog.json"

# shellcheck source=../lab/lib.sh
source "${DEMO_ROOT_DIR}/scripts/lab/lib.sh"

DEMO_KIND_CLUSTER_NAME="$CLUSTER_NAME"
DEMO_LAB_OPERATOR_PID_FILE="$OPERATOR_PID_FILE"
DEMO_LAB_OPERATOR_LOG="$OPERATOR_LOG"

info() {
    echo -e "\033[1;34m==>\033[0m $*" >&2
}

ok() {
    echo -e "\033[1;32m  OK:\033[0m $*" >&2
}

warn() {
    echo -e "\033[1;33m WARN:\033[0m $*" >&2
}

fail() {
    echo -e "\033[1;31m FAIL:\033[0m $*" >&2
    exit 1
}

ensure_demo_paths() {
    mkdir -p "$DEMO_TMP_ROOT" "$DEMO_BUNDLE_ROOT"
}

require_command() {
    command -v "$1" >/dev/null 2>&1 || fail "$1 is required for demo orchestration"
}

read_pid_file() {
    local pid_file="$1"
    if [[ ! -f "$pid_file" ]]; then
        return 1
    fi
    tr -d '[:space:]' <"$pid_file"
}

pid_is_running() {
    local pid="$1"
    [[ -n "$pid" ]] && kill -0 "$pid" 2>/dev/null
}

tracked_process_running() {
    local pid_file="$1"
    local pid

    pid="$(read_pid_file "$pid_file" || true)"
    if [[ -z "$pid" ]]; then
        return 1
    fi

    if pid_is_running "$pid"; then
        return 0
    fi

    rm -f "$pid_file"
    return 1
}

docker_container_exists() {
    local container="$1"
    docker ps -a --format '{{.Names}}' | grep -q "^${container}$"
}

docker_container_running() {
    local container="$1"
    docker ps --format '{{.Names}}' | grep -q "^${container}$"
}

container_network_ip() {
    local container="$1"
    local network="$2"

    docker inspect "$container" 2>/dev/null \
        | jq -r --arg network "$network" '.[0].NetworkSettings.Networks[$network].IPAddress // empty'
}

ensure_container_on_network() {
    local container="$1"
    local network="$2"
    local current_ip

    current_ip="$(container_network_ip "$container" "$network" || true)"
    if [[ -n "$current_ip" ]]; then
        ok "${container} already attached to docker network ${network}"
        return 0
    fi

    docker network connect "$network" "$container" >/dev/null
    ok "${container} attached to docker network ${network}"
}

stop_and_remove_docker_container() {
    local container="$1"
    local label="$2"

    if docker_container_running "$container"; then
        docker stop "$container" >/dev/null || true
        ok "${label} stopped (${container})"
    else
        ok "${label} was not running (${container})"
    fi

    if docker_container_exists "$container"; then
        docker rm "$container" >/dev/null || true
        ok "${label} removed (${container})"
    else
        ok "No ${label} container to remove (${container})"
    fi
}

listening_pid_for_port() {
    local port="$1"

    command -v lsof >/dev/null 2>&1 || return 1
    lsof -t -iTCP:"$port" -sTCP:LISTEN 2>/dev/null | head -n 1
}

adopt_listening_process() {
    local port="$1"
    local pid_file="$2"
    local label="$3"
    local command_pattern="$4"
    local pid
    local cmdline

    pid="$(listening_pid_for_port "$port" || true)"
    [[ -n "$pid" ]] || return 1

    cmdline="$(ps -p "$pid" -o args= 2>/dev/null || true)"
    [[ -n "$cmdline" ]] || return 1

    if ! echo "$cmdline" | grep -Eq "$command_pattern"; then
        return 1
    fi

    printf '%s\n' "$pid" >"$pid_file"
    ok "${label} already running (PID ${pid})"
    return 0
}

stop_tracked_process() {
    local pid_file="$1"
    local label="$2"
    local pid

    pid="$(read_pid_file "$pid_file" || true)"
    if [[ -z "$pid" ]]; then
        ok "No ${label} PID file — nothing to stop"
        return 0
    fi

    if pid_is_running "$pid"; then
        kill "$pid" 2>/dev/null || true
        wait "$pid" 2>/dev/null || true
        ok "${label} stopped (PID ${pid})"
    else
        ok "${label} PID file found but process was not running"
    fi

    rm -f "$pid_file"
}

wait_for_tcp_port() {
    local host="$1"
    local port="$2"
    local retries="${3:-30}"
    local sleep_secs="${4:-1}"

    for _ in $(seq 1 "$retries"); do
        if python3 - "$host" "$port" <<'PY' >/dev/null 2>&1
import socket
import sys

host = sys.argv[1]
port = int(sys.argv[2])
s = socket.socket()
try:
    s.settimeout(1.0)
    s.connect((host, port))
except OSError:
    raise SystemExit(1)
finally:
    s.close()
PY
        then
            return 0
        fi
        sleep "$sleep_secs"
    done

    return 1
}

wait_for_http() {
    local url="$1"
    local retries="${2:-30}"
    local sleep_secs="${3:-1}"

    for _ in $(seq 1 "$retries"); do
        if curl -fsS "$url" >/dev/null 2>&1; then
            return 0
        fi
        sleep "$sleep_secs"
    done

    return 1
}

kind_network_gateway() {
    require_command docker
    require_command jq

    local gateway
    gateway="$(
        docker network inspect kind 2>/dev/null \
            | jq -r '.[0].IPAM.Config[] | select(.Gateway | contains(".")) | .Gateway' \
            | head -n 1
    )"
    if [[ -z "$gateway" ]]; then
        gateway="$(
            docker network inspect kind 2>/dev/null \
                | jq -r '.[0].IPAM.Config[0].Gateway // empty' \
                | head -n 1
        )"
    fi
    [[ -n "$gateway" ]] || fail "failed to resolve the kind network gateway"
    printf '%s\n' "$gateway"
}

kind_network_ipv4_subnet() {
    require_command docker
    require_command jq

    local subnet
    subnet="$(
        docker network inspect "$DEMO_DOCKER_NETWORK" 2>/dev/null \
            | jq -r '.[0].IPAM.Config[] | select(.Subnet | contains(".")) | .Subnet' \
            | head -n 1
    )"
    [[ -n "$subnet" ]] || fail "failed to resolve the ${DEMO_DOCKER_NETWORK} IPv4 subnet"
    printf '%s\n' "$subnet"
}

kind_reserved_ipv4() {
    local host_offset="$1"
    local subnet

    subnet="$(kind_network_ipv4_subnet)"
    python3 - "$subnet" "$host_offset" <<'PY'
import ipaddress
import sys

network = ipaddress.ip_network(sys.argv[1], strict=False)
host_offset = int(sys.argv[2])
hosts = list(network.hosts())
if host_offset < 1 or host_offset > len(hosts):
    raise SystemExit(1)
print(hosts[host_offset - 1])
PY
}

kind_control_plane_api_base_url() {
    local api_ip

    api_ip="$(kind_reserved_ipv4 "$DEMO_API_NETWORK_IP_OFFSET")"
    printf 'http://%s:%s\n' "$api_ip" "$DEMO_API_PORT"
}

assert_port_available() {
    local host="$1"
    local port="$2"
    local label="$3"

    if ! python3 - "$host" "$port" <<'PY' >/dev/null 2>&1
import socket
import sys

host = sys.argv[1]
port = int(sys.argv[2])
family = socket.AF_INET6 if ":" in host else socket.AF_INET

sock = socket.socket(family)
sock.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
try:
    sock.bind((host, port))
except OSError:
    raise SystemExit(1)
finally:
    sock.close()
PY
    then
        fail "${label} port ${host}:${port} is already in use by an unmanaged process"
    fi
}

cleanup_demo_scratch() {
    rm -f \
        "$DEMO_COOKIE_JAR" \
        "$DEMO_BUNDLE_ARCHIVE" \
        "$DEMO_BUNDLE_ROOT_FILE" \
        "$DEMO_BUNDLE_METADATA_JSON" \
        "$DEMO_LAST_SIGNUP_JSON" \
        "$DEMO_LAST_SESSION_JSON" \
        "$DEMO_LAST_CLUSTER_JSON" \
        "$DEMO_LAST_AGENT_JSON" \
        "$DEMO_LAST_AGENTSET_JSON" \
        "$DEMO_LAST_TASK_JSON" \
        "$DEMO_LAST_QUOTA_JSON" \
        "$DEMO_LAST_HISTORY_JSON" \
        "$DEMO_LAST_RECENT_HISTORY_JSON" \
        "$DEMO_LAST_AUDIT_JSON" \
        "$DEMO_LAST_LLM_JSON"
    rm -rf "$DEMO_BUNDLE_ROOT"
    mkdir -p "$DEMO_BUNDLE_ROOT"
}

reset_demo_bundle_state() {
    rm -f \
        "$DEMO_BUNDLE_ARCHIVE" \
        "$DEMO_BUNDLE_ROOT_FILE" \
        "$DEMO_BUNDLE_METADATA_JSON" \
        "$DEMO_LAST_CLUSTER_JSON"
    rm -rf "$DEMO_BUNDLE_ROOT"
    mkdir -p "$DEMO_BUNDLE_ROOT"
}

api_request() {
    local method="$1"
    local path="$2"
    local output="$3"
    local auth_mode="${4:-anonymous}"
    local data="${5:-}"
    local status
    local args=(-sS -o "$output" -w "%{http_code}" -X "$method")

    case "$auth_mode" in
        anonymous) ;;
        session) args+=(-b "$DEMO_COOKIE_JAR" -c "$DEMO_COOKIE_JAR") ;;
        *) fail "unknown auth mode '${auth_mode}'" ;;
    esac

    if [[ -n "$data" ]]; then
        args+=(-H "content-type: application/json" --data "$data")
    fi

    status="$(curl "${args[@]}" "${DEMO_API_BASE_URL}${path}" || true)"
    if [[ -z "$status" ]]; then
        status="000"
    fi

    printf '%s\n' "$status"
}

current_owner_session_ok() {
    [[ -f "$DEMO_COOKIE_JAR" ]] || return 1
    [[ "$(api_request GET /v1/sessions/current "$DEMO_LAST_SESSION_JSON" session)" == "200" ]]
}

login_demo_owner() {
    local payload
    local status

    payload="$(
        jq -nc \
            --arg email "$DEMO_OWNER_EMAIL" \
            --arg password "$DEMO_OWNER_PASSWORD" \
            '{email: $email, password: $password}'
    )"
    status="$(api_request POST /v1/sessions "$DEMO_LAST_SESSION_JSON" session "$payload")"
    [[ "$status" == "200" ]] || {
        cat "$DEMO_LAST_SESSION_JSON" >&2 || true
        fail "owner login failed with HTTP ${status}"
    }
}

ensure_demo_owner_session() {
    local payload
    local status

    ensure_demo_paths
    if current_owner_session_ok; then
        ok "Reusing existing owner session (${DEMO_OWNER_EMAIL})"
        return 0
    fi

    payload="$(
        jq -nc \
            --arg display_name "$DEMO_OWNER_DISPLAY_NAME" \
            --arg slug "$DEMO_OWNER_SLUG" \
            --arg email "$DEMO_OWNER_EMAIL" \
            --arg password "$DEMO_OWNER_PASSWORD" \
            '{display_name: $display_name, slug: $slug, email: $email, password: $password}'
    )"
    status="$(api_request POST /v1/companies "$DEMO_LAST_SIGNUP_JSON" session "$payload")"
    case "$status" in
        201)
            cp "$DEMO_LAST_SIGNUP_JSON" "$DEMO_LAST_SESSION_JSON"
            ok "Created demo owner workspace (${DEMO_OWNER_SLUG})"
            ;;
        409)
            warn "Demo owner workspace already exists; logging in instead"
            login_demo_owner
            ;;
        *)
            cat "$DEMO_LAST_SIGNUP_JSON" >&2 || true
            fail "owner signup failed with HTTP ${status}"
            ;;
    esac

    current_owner_session_ok || fail "owner session was not established"
}

request_bootstrap_bundle_metadata() {
    local payload
    local status

    payload="$(
        jq -nc \
            --arg cluster_name "$DEMO_KIND_CLUSTER_NAME" \
            --arg namespace "$DEMO_BUNDLE_NAMESPACE" \
            --arg helm_release_name "$DEMO_BUNDLE_RELEASE_NAME" \
            '{
              cluster_name: $cluster_name,
              namespace: $namespace,
              helm_release_name: $helm_release_name
            }'
    )"
    status="$(api_request POST /v1/bootstrap/bundle "$DEMO_BUNDLE_METADATA_JSON" session "$payload")"
    [[ "$status" == "200" ]] || {
        cat "$DEMO_BUNDLE_METADATA_JSON" >&2 || true
        fail "bootstrap bundle metadata request failed with HTTP ${status}"
    }
    jq -e '
        .cluster_id and
        .cluster_name and
        .namespace and
        .helm_release_name and
        .archive_name and
        .chart_directory and
        .values_file_name and
        .install_readme_name and
        .download_path
    ' "$DEMO_BUNDLE_METADATA_JSON" >/dev/null || fail "bootstrap bundle metadata was incomplete"
}

download_bootstrap_bundle() {
    local download_path
    local status

    download_path="$(jq -er '.download_path' "$DEMO_BUNDLE_METADATA_JSON")"
    status="$(api_request POST "$download_path" "$DEMO_BUNDLE_ARCHIVE" session '{}')"
    [[ "$status" == "200" ]] || fail "bootstrap bundle download failed with HTTP ${status}"
    [[ -s "$DEMO_BUNDLE_ARCHIVE" ]] || fail "bootstrap bundle archive was empty"
}

extract_bootstrap_bundle() {
    local bundle_root

    rm -rf "$DEMO_BUNDLE_ROOT"
    mkdir -p "$DEMO_BUNDLE_ROOT"
    tar -xzf "$DEMO_BUNDLE_ARCHIVE" -C "$DEMO_BUNDLE_ROOT"
    bundle_root="$(find "$DEMO_BUNDLE_ROOT" -mindepth 1 -maxdepth 1 -type d | head -n 1)"
    [[ -n "$bundle_root" ]] || fail "failed to determine extracted bootstrap bundle root"
    printf '%s\n' "$bundle_root" >"$DEMO_BUNDLE_ROOT_FILE"
}

current_bootstrap_bundle_root() {
    if [[ -f "$DEMO_BUNDLE_ROOT_FILE" ]]; then
        tr -d '[:space:]' <"$DEMO_BUNDLE_ROOT_FILE"
        return 0
    fi

    find "$DEMO_BUNDLE_ROOT" -mindepth 1 -maxdepth 1 -type d | head -n 1
}

bootstrap_bundle_chart_path() {
    local bundle_root
    bundle_root="$(current_bootstrap_bundle_root)"
    [[ -n "$bundle_root" ]] || fail "bootstrap bundle root is unavailable"
    printf '%s/%s\n' "$bundle_root" "$(jq -er '.chart_directory' "$DEMO_BUNDLE_METADATA_JSON")"
}

bootstrap_bundle_values_path() {
    local bundle_root
    bundle_root="$(current_bootstrap_bundle_root)"
    [[ -n "$bundle_root" ]] || fail "bootstrap bundle root is unavailable"
    printf '%s/%s\n' "$bundle_root" "$(jq -er '.values_file_name' "$DEMO_BUNDLE_METADATA_JSON")"
}

bootstrap_bundle_readme_path() {
    local bundle_root
    bundle_root="$(current_bootstrap_bundle_root)"
    [[ -n "$bundle_root" ]] || fail "bootstrap bundle root is unavailable"
    printf '%s/%s\n' "$bundle_root" "$(jq -er '.install_readme_name' "$DEMO_BUNDLE_METADATA_JSON")"
}

build_and_load_demo_operator_image() {
    require_command docker
    require_command kind

    if ! kind get clusters 2>/dev/null | grep -q "^${DEMO_KIND_CLUSTER_NAME}$"; then
        fail "kind cluster '${DEMO_KIND_CLUSTER_NAME}' is not running"
    fi

    info "Building local operator image ${DEMO_OPERATOR_IMAGE}..."
    docker build -t "$DEMO_OPERATOR_IMAGE" -f "$DEMO_ROOT_DIR/Dockerfile.operator" "$DEMO_ROOT_DIR"
    ok "Built local operator image ${DEMO_OPERATOR_IMAGE}"

    kind load docker-image "$DEMO_OPERATOR_IMAGE" --name "$DEMO_KIND_CLUSTER_NAME"
    ok "Loaded ${DEMO_OPERATOR_IMAGE} into kind cluster ${DEMO_KIND_CLUSTER_NAME}"
}

stop_lab_operator_for_demo() {
    local pid

    pid="$(read_pid_file "$DEMO_LAB_OPERATOR_PID_FILE" || true)"
    if [[ -z "$pid" ]]; then
        ok "Lab operator is not running"
        return 0
    fi

    if pid_is_running "$pid"; then
        kill "$pid" 2>/dev/null || true
        wait "$pid" 2>/dev/null || true
        ok "Stopped host-run lab operator (PID ${pid}) before in-cluster install"
    else
        ok "Lab operator PID file found but process was not running"
    fi

    rm -f "$DEMO_LAB_OPERATOR_PID_FILE"
}

wait_for_current_cluster_healthy() {
    local expected_cluster_name="$1"
    local expected_namespace="$2"
    local expected_release_name="$3"
    local retries="${4:-120}"
    local sleep_secs="${5:-2}"
    local status

    for _ in $(seq 1 "$retries"); do
        status="$(api_request GET /v1/clusters/current "$DEMO_LAST_CLUSTER_JSON" session)"
        if [[ "$status" == "200" ]] && jq -e \
            --arg cluster_name "$expected_cluster_name" \
            --arg namespace "$expected_namespace" \
            --arg release_name "$expected_release_name" \
            '
                .cluster_name == $cluster_name and
                .namespace == $namespace and
                .helm_release_name == $release_name and
                .registered_at != null and
                .last_heartbeat_at != null and
                .connection_health == "healthy"
            ' "$DEMO_LAST_CLUSTER_JSON" >/dev/null 2>&1; then
            return 0
        fi
        sleep "$sleep_secs"
    done

    return 1
}

wait_for_owner_resource_applied() {
    local path="$1"
    local output="$2"
    local desired_revision="$3"
    local retries="${4:-120}"
    local sleep_secs="${5:-2}"
    local status

    for _ in $(seq 1 "$retries"); do
        status="$(api_request GET "$path" "$output" session)"
        if [[ "$status" == "200" ]] && jq -e \
            --argjson desired_revision "$desired_revision" \
            '
                .desired_revision >= $desired_revision and
                .sync_state == "applied" and
                .last_synced_at != null and
                (.last_sync_error == null or .last_sync_error == "")
            ' "$output" >/dev/null 2>&1; then
            return 0
        fi
        sleep "$sleep_secs"
    done

    return 1
}

dump_demo_diagnostics() {
    local namespace="${1:-}"

    echo ""
    echo "==> Demo diagnostics"
    if [[ -f "$DEMO_LAST_CLUSTER_JSON" ]]; then
        echo ""
        echo "-- /v1/clusters/current"
        cat "$DEMO_LAST_CLUSTER_JSON"
    fi
    if [[ -f "$DEMO_BUNDLE_METADATA_JSON" ]]; then
        echo ""
        echo "-- bootstrap bundle metadata"
        cat "$DEMO_BUNDLE_METADATA_JSON"
    fi
    echo ""
    echo "-- hosted API container"
    docker ps -a --filter "name=^/${DEMO_API_CONTAINER}$" --format 'table {{.Names}}\t{{.Status}}\t{{.Ports}}' 2>/dev/null || true
    echo ""
    echo "-- kind clusters"
    kind get clusters 2>/dev/null || true
    echo ""
    echo "-- kubectl get pods -A"
    kubectl get pods -A 2>/dev/null || true
    if [[ -n "$namespace" ]]; then
        echo ""
        echo "-- kubectl get all -n ${namespace}"
        kubectl get all -n "$namespace" 2>/dev/null || true
        echo ""
        echo "-- kubectl describe deployment/hiveplane-operator -n ${namespace}"
        kubectl describe deployment/hiveplane-operator -n "$namespace" 2>/dev/null || true
        echo ""
        echo "-- kubectl logs deployment/hiveplane-operator -n ${namespace}"
        kubectl logs deployment/hiveplane-operator -n "$namespace" --tail=80 2>/dev/null || true
    fi
    echo ""
    echo "-- hosted API logs"
    if docker_container_exists "$DEMO_API_CONTAINER"; then
        docker logs "$DEMO_API_CONTAINER" --tail 80 2>/dev/null || true
    else
        tail -n 80 "$DEMO_API_LOG" 2>/dev/null || true
    fi
    echo ""
    echo "-- workspace UI log tail"
    tail -n 80 "$DEMO_WEB_LOG" 2>/dev/null || true
    echo ""
    echo "-- lab operator log tail"
    tail -n 80 "$DEMO_LAB_OPERATOR_LOG" 2>/dev/null || true
}
