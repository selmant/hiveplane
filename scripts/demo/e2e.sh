#!/usr/bin/env bash
set -euo pipefail

# shellcheck source=lib.sh
source "$(cd "$(dirname "$0")" && pwd)/lib.sh"

ACTIVE_NAMESPACE="${DEMO_E2E_NAMESPACE:-default}"
RUN_ID="$(date +%s)"
E2E_AGENT_NAME="demo-echo-agent-${RUN_ID}"
E2E_AGENTSET_NAME="demo-echo-agent-${RUN_ID}"
E2E_TASK_NAME="demo-echo-task-${RUN_ID}"
E2E_AGENTSET_LABEL="hiveplane.dev/agent=${E2E_AGENTSET_NAME}"

dump_demo_e2e_diagnostics() {
    echo ""
    echo "==> Hosted demo e2e diagnostics"
    for artifact in \
        "$DEMO_LAST_AGENT_JSON" \
        "$DEMO_LAST_AGENTSET_JSON" \
        "$DEMO_LAST_TASK_JSON" \
        "$DEMO_LAST_QUOTA_JSON" \
        "$DEMO_LAST_HISTORY_JSON" \
        "$DEMO_LAST_RECENT_HISTORY_JSON" \
        "$DEMO_LAST_AUDIT_JSON"; do
        if [[ -f "$artifact" ]]; then
            echo ""
            echo "-- $(basename "$artifact")"
            cat "$artifact"
        fi
    done

    echo ""
    echo "-- kubectl get agent,agent,agenttask -n ${ACTIVE_NAMESPACE}"
    kubectl get agent,agent,agenttask -n "$ACTIVE_NAMESPACE" 2>/dev/null || true
    echo ""
    echo "-- kubectl get pods -n ${ACTIVE_NAMESPACE} -l ${E2E_AGENTSET_LABEL}"
    kubectl get pods -n "$ACTIVE_NAMESPACE" -l "$E2E_AGENTSET_LABEL" -o wide 2>/dev/null || true

    if kubectl get agent "$E2E_AGENT_NAME" -n "$ACTIVE_NAMESPACE" >/dev/null 2>&1; then
        echo ""
        echo "-- kubectl get agent/${E2E_AGENT_NAME} -n ${ACTIVE_NAMESPACE} -o yaml"
        kubectl get agent "$E2E_AGENT_NAME" -n "$ACTIVE_NAMESPACE" -o yaml 2>/dev/null || true
    fi
    if kubectl get agent "$E2E_AGENTSET_NAME" -n "$ACTIVE_NAMESPACE" >/dev/null 2>&1; then
        echo ""
        echo "-- kubectl describe agent/${E2E_AGENTSET_NAME} -n ${ACTIVE_NAMESPACE}"
        kubectl describe agent "$E2E_AGENTSET_NAME" -n "$ACTIVE_NAMESPACE" 2>/dev/null || true
    fi
    if kubectl get agenttask "$E2E_TASK_NAME" -n "$ACTIVE_NAMESPACE" >/dev/null 2>&1; then
        echo ""
        echo "-- kubectl describe agenttask/${E2E_TASK_NAME} -n ${ACTIVE_NAMESPACE}"
        kubectl describe agenttask "$E2E_TASK_NAME" -n "$ACTIVE_NAMESPACE" 2>/dev/null || true
    fi
    if kubectl get pods -n "$ACTIVE_NAMESPACE" -l "$E2E_AGENTSET_LABEL" >/dev/null 2>&1; then
        echo ""
        echo "-- kubectl logs -n ${ACTIVE_NAMESPACE} -l ${E2E_AGENTSET_LABEL} --tail=120"
        kubectl logs -n "$ACTIVE_NAMESPACE" -l "$E2E_AGENTSET_LABEL" --tail=120 2>/dev/null || true
    fi

    dump_demo_diagnostics "$ACTIVE_NAMESPACE"
}

on_error() {
    dump_demo_e2e_diagnostics
}

trap on_error ERR

wait_for_kubectl_resource() {
    local kind="$1"
    local name="$2"
    local retries="${3:-120}"
    local sleep_secs="${4:-2}"

    for _ in $(seq 1 "$retries"); do
        if kubectl get "$kind" "$name" -n "$ACTIVE_NAMESPACE" >/dev/null 2>&1; then
            return 0
        fi
        sleep "$sleep_secs"
    done

    return 1
}

wait_for_agent_pod_running() {
    local retries="${1:-120}"
    local sleep_secs="${2:-2}"

    for _ in $(seq 1 "$retries"); do
        if kubectl get pods -n "$ACTIVE_NAMESPACE" -l "$E2E_AGENTSET_LABEL" -o json \
            | jq -e '
                any(.items[]?;
                    .status.phase == "Running" and
                    any(.status.conditions[]?; .type == "Ready" and .status == "True")
                )
            ' >/dev/null 2>&1; then
            return 0
        fi
        sleep "$sleep_secs"
    done

    return 1
}

wait_for_task_terminal() {
    local retries="${1:-180}"
    local sleep_secs="${2:-2}"
    local phase

    for _ in $(seq 1 "$retries"); do
        phase="$(
            kubectl get agenttask "$E2E_TASK_NAME" -n "$ACTIVE_NAMESPACE" \
                -o jsonpath='{.status.phase}' 2>/dev/null || true
        )"
        if [[ "$phase" == "Succeeded" ]]; then
            return 0
        fi
        if [[ "$phase" == "Failed" ]]; then
            return 1
        fi
        sleep "$sleep_secs"
    done

    return 1
}

wait_for_agent_quota_view() {
    local desired_revision="$1"
    local retries="${2:-180}"
    local sleep_secs="${3:-2}"
    local status

    for _ in $(seq 1 "$retries"); do
        status="$(api_request GET "/v1/agents/${ACTIVE_NAMESPACE}/${E2E_AGENTSET_NAME}/quota" "$DEMO_LAST_QUOTA_JSON" session)"
        if [[ "$status" == "200" ]] && jq -e \
            --argjson desired_revision "$desired_revision" \
            '
                .desiredRevision >= $desired_revision and
                .budget.maxTokensPerHour == 1500 and
                .budget.maxCostPerDay == "$25.00" and
                .budget.action == "throttle" and
                .runtime.currentTokens > 0 and
                .runtime.currentCostUsd > 0
            ' "$DEMO_LAST_QUOTA_JSON" >/dev/null 2>&1; then
            return 0
        fi
        sleep "$sleep_secs"
    done

    return 1
}

wait_for_task_history_views() {
    local retries="${1:-180}"
    local sleep_secs="${2:-2}"
    local history_status
    local recent_status

    for _ in $(seq 1 "$retries"); do
        history_status="$(api_request GET "/v1/tasks/${ACTIVE_NAMESPACE}/${E2E_TASK_NAME}/history?limit=10" "$DEMO_LAST_HISTORY_JSON" session)"
        recent_status="$(api_request GET "/v1/tasks/history/recent?limit=20" "$DEMO_LAST_RECENT_HISTORY_JSON" session)"
        if [[ "$history_status" == "200" ]] \
            && [[ "$recent_status" == "200" ]] \
            && jq -e \
                --arg namespace "$ACTIVE_NAMESPACE" \
                --arg task_name "$E2E_TASK_NAME" \
                '
                    (.items | length) > 0 and
                    .items[0].task.namespace == $namespace and
                    .items[0].task.taskName == $task_name and
                    (.items[0].task.historyRef | length) > 0 and
                    .items[0].runCount >= 2
                ' "$DEMO_LAST_HISTORY_JSON" >/dev/null 2>&1 \
            && jq -e \
                --arg namespace "$ACTIVE_NAMESPACE" \
                --arg task_name "$E2E_TASK_NAME" \
                '
                    any(.items[]?;
                        .task.namespace == $namespace and
                        .task.taskName == $task_name and
                        (.task.historyRef | length) > 0 and
                        .runCount >= 2
                    )
                ' "$DEMO_LAST_RECENT_HISTORY_JSON" >/dev/null 2>&1; then
            return 0
        fi
        sleep "$sleep_secs"
    done

    return 1
}

wait_for_audit_visibility() {
    local retries="${1:-60}"
    local sleep_secs="${2:-2}"
    local status

    for _ in $(seq 1 "$retries"); do
        status="$(api_request GET "/v1/audit/events?limit=100" "$DEMO_LAST_AUDIT_JSON" session)"
        if [[ "$status" == "200" ]] && jq -e \
            --arg namespace "$ACTIVE_NAMESPACE" \
            --arg agent_name "$E2E_AGENT_NAME" \
            --arg agent_name "$E2E_AGENTSET_NAME" \
            --arg task_name "$E2E_TASK_NAME" \
            '
                def has_event($event_type; $kind; $name):
                    any(.items[]?;
                        .eventType == $event_type and
                        .target.kind == $kind and
                        .target.namespace == $namespace and
                        .target.name == $name
                    );

                has_event("owner-resource-write"; "Agent"; $agent_name) and
                has_event("owner-resource-write"; "Agent"; $agent_name) and
                has_event("owner-resource-write"; "AgentTask"; $task_name) and
                has_event("owner-quota-update"; "Agent"; $agent_name)
            ' "$DEMO_LAST_AUDIT_JSON" >/dev/null 2>&1; then
            return 0
        fi
        sleep "$sleep_secs"
    done

    return 1
}

ensure_demo_paths

for cmd in jq kubectl curl; do
    require_command "$cmd"
done

info "Step 1: ensure the hosted demo stack is seeded"
bash "$DEMO_ROOT_DIR/scripts/demo/seed.sh"

EXPECTED_CLUSTER_NAME="$(jq -er '.cluster_name' "$DEMO_BUNDLE_METADATA_JSON")"
CLUSTER_NAMESPACE="$(jq -er '.namespace' "$DEMO_BUNDLE_METADATA_JSON")"
RELEASE_NAME="$(jq -er '.helm_release_name' "$DEMO_BUNDLE_METADATA_JSON")"

create_agent_payload="$(
    jq -nc \
        --arg namespace "$ACTIVE_NAMESPACE" \
        --arg name "$E2E_AGENT_NAME" \
        --arg image "$ECHO_AGENT_IMAGE" \
        '{
            namespace: $namespace,
            name: $name,
            spec: {
                image: $image,
                runtime: "python"
            }
        }'
)"

create_agent_payload="$(
    jq -nc \
        --arg namespace "$ACTIVE_NAMESPACE" \
        --arg name "$E2E_AGENTSET_NAME" \
        --arg agent_ref "$E2E_AGENT_NAME" \
        --arg history_root "$MINIO_BUCKET" \
        --arg max_cost '$10.00' \
        '{
            namespace: $namespace,
            name: $name,
            spec: {
                agentRef: $agent_ref,
                scaling: {
                    minReplicas: 1,
                    maxReplicas: 1
                },
                budget: {
                    maxTokensPerHour: 1000,
                    maxCostPerDay: $max_cost,
                    action: "alert"
                },
                historyConfig: {
                    ttl: "7d",
                    backend: "s3",
                    root: $history_root,
                    credentialsSecret: "history-s3-creds",
                    recoveryMode: "resume"
                }
            }
        }'
)"

create_task_payload="$(
    jq -nc \
        --arg namespace "$ACTIVE_NAMESPACE" \
        --arg name "$E2E_TASK_NAME" \
        --arg agent_ref "$E2E_AGENTSET_NAME" \
        '{
            namespace: $namespace,
            name: $name,
            spec: {
                agentRef: $agent_ref,
                retries: 1,
                input: {
                    prompt: "RETRY_ONCE: prove hosted runtime recovery, history capture, and audit visibility"
                },
                timeout: "2m"
            }
        }'
)"

update_quota_payload="$(
    jq -nc \
        --arg max_cost '$25.00' \
        '{
            budget: {
                maxTokensPerHour: 1500,
                maxCostPerDay: $max_cost,
                action: "throttle"
            }
        }'
)"

info "Step 2: create desired resources through the hosted API"
agent_status="$(api_request POST /v1/agents "$DEMO_LAST_AGENT_JSON" session "$create_agent_payload")"
[[ "$agent_status" == "201" ]] || {
    cat "$DEMO_LAST_AGENT_JSON" >&2 || true
    fail "failed to create hosted Agent (HTTP ${agent_status})"
}
AGENT_REVISION="$(jq -er '.desired_revision' "$DEMO_LAST_AGENT_JSON")"

agent_status="$(api_request POST /v1/agents "$DEMO_LAST_AGENTSET_JSON" session "$create_agent_payload")"
[[ "$agent_status" == "201" ]] || {
    cat "$DEMO_LAST_AGENTSET_JSON" >&2 || true
    fail "failed to create hosted Agent (HTTP ${agent_status})"
}
AGENTSET_REVISION="$(jq -er '.desired_revision' "$DEMO_LAST_AGENTSET_JSON")"

task_status="$(api_request POST /v1/agent-tasks "$DEMO_LAST_TASK_JSON" session "$create_task_payload")"
[[ "$task_status" == "201" ]] || {
    cat "$DEMO_LAST_TASK_JSON" >&2 || true
    fail "failed to create hosted AgentTask (HTTP ${task_status})"
}
TASK_REVISION="$(jq -er '.desired_revision' "$DEMO_LAST_TASK_JSON")"

quota_status="$(api_request PUT "/v1/agents/${ACTIVE_NAMESPACE}/${E2E_AGENTSET_NAME}/quota" "$DEMO_LAST_QUOTA_JSON" session "$update_quota_payload")"
[[ "$quota_status" == "200" ]] || {
    cat "$DEMO_LAST_QUOTA_JSON" >&2 || true
    fail "failed to update hosted Agent set quota (HTTP ${quota_status})"
}
UPDATED_AGENTSET_REVISION="$(jq -er '.desiredRevision' "$DEMO_LAST_QUOTA_JSON")"
ok "Created Agent, Agent set, AgentTask, and quota update via live hosted routes"

info "Step 3: wait for owner-visible desired resources to report applied sync"
wait_for_owner_resource_applied "/v1/agents/${ACTIVE_NAMESPACE}/${E2E_AGENT_NAME}" "$DEMO_LAST_AGENT_JSON" "$AGENT_REVISION" 120 2 \
    || fail "hosted Agent set never reported sync_state=applied"
wait_for_owner_resource_applied "/v1/agents/${ACTIVE_NAMESPACE}/${E2E_AGENTSET_NAME}" "$DEMO_LAST_AGENTSET_JSON" "$UPDATED_AGENTSET_REVISION" 120 2 \
    || fail "hosted Agent set never reported sync_state=applied"
wait_for_owner_resource_applied "/v1/agent-tasks/${ACTIVE_NAMESPACE}/${E2E_TASK_NAME}" "$DEMO_LAST_TASK_JSON" "$TASK_REVISION" 120 2 \
    || fail "hosted AgentTask never reported sync_state=applied"
ok "Hosted desired resources reported applied sync state"

info "Step 4: wait for synced resources to appear in the cluster"
wait_for_kubectl_resource agent "$E2E_AGENT_NAME" 90 2 \
    || fail "synced Agent set never appeared in namespace ${ACTIVE_NAMESPACE}"
wait_for_kubectl_resource agent "$E2E_AGENTSET_NAME" 90 2 \
    || fail "synced Agent set never appeared in namespace ${ACTIVE_NAMESPACE}"
wait_for_kubectl_resource agenttask "$E2E_TASK_NAME" 90 2 \
    || fail "synced AgentTask never appeared in namespace ${ACTIVE_NAMESPACE}"
wait_for_agent_pod_running 120 2 \
    || fail "agent set pod never reached Running/Ready"
ok "Cluster resources and agent pod are present"

info "Step 5: wait for the hosted-created task to reach a terminal state"
wait_for_task_terminal 180 2 || fail "hosted-created AgentTask reached Failed or never completed"
kubectl get agenttask "$E2E_TASK_NAME" -n "$ACTIVE_NAMESPACE" -o json \
    | jq -e '
        .status.phase == "Succeeded" and
        (.status.historyRef | length) > 0 and
        (.status.runCount // 0) >= 2
    ' >/dev/null || fail "AgentTask status never exposed historyRef and runCount >= 2"
ok "Task execution reached Succeeded with historyRef and retry evidence"

info "Step 6: wait for owner-visible quota and history read models"
wait_for_agent_quota_view "$UPDATED_AGENTSET_REVISION" 180 2 \
    || fail "owner quota route never exposed updated budget plus runtime usage"
wait_for_task_history_views 180 2 \
    || fail "owner task history routes never exposed the expected execution summary"
ok "Quota and history read models are visible through the hosted API"

info "Step 7: verify owner-visible audit evidence and cluster health"
wait_for_audit_visibility 60 2 \
    || fail "owner audit stream never exposed the expected resource/quota events"
wait_for_current_cluster_healthy "$EXPECTED_CLUSTER_NAME" "$CLUSTER_NAMESPACE" "$RELEASE_NAME" 30 2 \
    || fail "current cluster route regressed during hosted e2e"
ok "Audit stream and cluster health remain healthy"

echo ""
echo "========================================="
echo "  Hosted Demo E2E Passed"
echo "========================================="
info "Namespace:     ${ACTIVE_NAMESPACE}"
info "Agent:         ${E2E_AGENT_NAME}"
info "Agent set:      ${E2E_AGENTSET_NAME}"
info "Task:          ${E2E_TASK_NAME}"
info "Quota route:   ${DEMO_API_BASE_URL}/v1/agents/${ACTIVE_NAMESPACE}/${E2E_AGENTSET_NAME}/quota"
info "History route: ${DEMO_API_BASE_URL}/v1/tasks/${ACTIVE_NAMESPACE}/${E2E_TASK_NAME}/history"
info "Audit route:   ${DEMO_API_BASE_URL}/v1/audit/events"
echo ""
