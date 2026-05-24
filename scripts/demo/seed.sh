#!/usr/bin/env bash
set -euo pipefail

# shellcheck source=lib.sh
source "$(cd "$(dirname "$0")" && pwd)/lib.sh"

ACTIVE_NAMESPACE=""

DEMO_SEED_RESOURCE_NAMESPACE="${DEMO_SEED_RESOURCE_NAMESPACE:-default}"

# Primary agent + tasks (echo / smoke tests)
DEMO_SEED_AGENT_NAME="${DEMO_SEED_AGENT_NAME:-demo-seed-agent}"
DEMO_SEED_TASK_NAME="${DEMO_SEED_TASK_NAME:-demo-seed-echo-task}"
DEMO_SEED_APPROVAL_TASK_NAME="${DEMO_SEED_APPROVAL_TASK_NAME:-demo-seed-approval-task}"

# Research agent + tasks
DEMO_SEED_RESEARCH_AGENT_NAME="${DEMO_SEED_RESEARCH_AGENT_NAME:-research-agent}"
DEMO_SEED_WEEKLY_SUMMARY_TASK="${DEMO_SEED_WEEKLY_SUMMARY_TASK:-research-weekly-summary}"
DEMO_SEED_COMPETITOR_TASK="${DEMO_SEED_COMPETITOR_TASK:-research-competitor-analysis}"

# Code assistant agent + tasks
DEMO_SEED_CODE_AGENT_NAME="${DEMO_SEED_CODE_AGENT_NAME:-code-assistant}"
DEMO_SEED_CODE_REVIEW_TASK="${DEMO_SEED_CODE_REVIEW_TASK:-code-review-main}"
DEMO_SEED_TEST_GEN_TASK="${DEMO_SEED_TEST_GEN_TASK:-generate-test-coverage}"

on_error() {
    dump_demo_diagnostics "$ACTIVE_NAMESPACE"
}

trap on_error ERR

seed_desired_resource() {
    local label="$1"
    local collection_path="$2"
    local namespace="$3"
    local name="$4"
    local create_payload="$5"
    local update_payload="$6"
    local output="$7"
    local status

    status="$(api_request POST "$collection_path" "$output" session "$create_payload")"
    case "$status" in
        201)
            ok "Created demo ${label} (${namespace}/${name})"
            ;;
        409)
            warn "Demo ${label} already exists; updating ${namespace}/${name}"
            status="$(api_request PUT "${collection_path}/${namespace}/${name}" "$output" session "$update_payload")"
            [[ "$status" == "200" ]] || {
                cat "$output" >&2 || true
                fail "failed to update demo ${label} (HTTP ${status})"
            }
            ok "Updated demo ${label} (${namespace}/${name})"
            ;;
        *)
            cat "$output" >&2 || true
            fail "failed to create demo ${label} (HTTP ${status})"
            ;;
    esac
}



seed_llm_catalog() {
    local namespace="$1"
    local status
    local payload

    info "Step 7.5: Seeding LLM catalog (Secret Refs & Model Profiles)..."

    # Create dummy underlying Kubernetes secrets so the pods can mount them
    kubectl create secret generic openai-credentials -n "$namespace" --from-literal=api-key=dummy-openai-key --dry-run=client -o yaml | kubectl apply -f -
    kubectl create secret generic anthropic-credentials -n "$namespace" --from-literal=api-key=dummy-anthropic-key --dry-run=client -o yaml | kubectl apply -f -

    # OpenAI Secret Ref
    payload="$(jq -nc --arg ns "$namespace" '{name: "openai-credentials", provider: "openai", namespace: $ns, secretName: "openai-credentials", description: "Seeded OpenAI credentials"}')"
    status="$(api_request PUT "/v1/llm/secret-refs/openai-credentials" "$DEMO_LAST_LLM_JSON" session "$payload")"
    [[ "$status" == "200" || "$status" == "201" ]] || {
        cat "$DEMO_LAST_LLM_JSON" >&2 || true
        fail "failed to seed openai-credentials (HTTP ${status})"
    }

    # Anthropic Secret Ref
    payload="$(jq -nc --arg ns "$namespace" '{name: "anthropic-credentials", provider: "anthropic", namespace: $ns, secretName: "anthropic-credentials", description: "Seeded Anthropic credentials"}')"
    status="$(api_request PUT "/v1/llm/secret-refs/anthropic-credentials" "$DEMO_LAST_LLM_JSON" session "$payload")"
    [[ "$status" == "200" || "$status" == "201" ]] || {
        cat "$DEMO_LAST_LLM_JSON" >&2 || true
        fail "failed to seed anthropic-credentials (HTTP ${status})"
    }

    # GPT-4o-mini Profile
    payload="$(jq -nc '{name: "gpt-4o-mini-demo", provider: "openai", modelName: "gpt-4o-mini", defaultSecretRef: "openai-credentials", description: "Default OpenAI fast model"}')"
    status="$(api_request PUT "/v1/llm/model-profiles/gpt-4o-mini-demo" "$DEMO_LAST_LLM_JSON" session "$payload")"
    [[ "$status" == "200" || "$status" == "201" ]] || {
        cat "$DEMO_LAST_LLM_JSON" >&2 || true
        fail "failed to seed gpt-4o-mini-demo (HTTP ${status})"
    }

    # GPT-4.1 Profile
    payload="$(jq -nc '{name: "gpt-4.1-demo", provider: "openai", modelName: "gpt-4.1", defaultSecretRef: "openai-credentials", description: "Advanced OpenAI model"}')"
    status="$(api_request PUT "/v1/llm/model-profiles/gpt-4.1-demo" "$DEMO_LAST_LLM_JSON" session "$payload")"
    [[ "$status" == "200" || "$status" == "201" ]] || {
        cat "$DEMO_LAST_LLM_JSON" >&2 || true
        fail "failed to seed gpt-4.1-demo (HTTP ${status})"
    }

    # Claude 3.5 Sonnet Profile
    payload="$(jq -nc '{name: "claude-3-5-sonnet-demo", provider: "anthropic", modelName: "claude-3-5-sonnet-latest", defaultSecretRef: "anthropic-credentials", description: "Advanced Anthropic model"}')"
    status="$(api_request PUT "/v1/llm/model-profiles/claude-3-5-sonnet-demo" "$DEMO_LAST_LLM_JSON" session "$payload")"
    [[ "$status" == "200" || "$status" == "201" ]] || {
        cat "$DEMO_LAST_LLM_JSON" >&2 || true
        fail "failed to seed claude-3-5-sonnet-demo (HTTP ${status})"
    }

    ok "Seeded LLM catalog successfully"
}

seed_demo_data() {
    local namespace="$1"
    local create_agent_payload
    local update_agent_payload
    local create_task_payload
    local update_task_payload
    local create_approval_task_payload
    local update_approval_task_payload
    local update_quota_payload
    local quota_status
    local agent_revision
    local task_revision
    local approval_task_revision
    local quota_revision
    # research agent
    local create_research_agent_payload
    local update_research_agent_payload
    local create_weekly_summary_payload
    local update_weekly_summary_payload
    local create_competitor_task_payload
    local update_competitor_task_payload
    local research_agent_revision
    local research_quota_revision
    # code assistant agent
    local create_code_agent_payload
    local update_code_agent_payload
    local create_code_review_payload
    local update_code_review_payload
    local create_test_gen_payload
    local update_test_gen_payload
    local code_agent_revision
    local code_quota_revision

    create_agent_payload="$(
        jq -nc \
            --arg namespace "$namespace" \
            --arg name "$DEMO_SEED_AGENT_NAME" \
            --arg image "$ECHO_AGENT_IMAGE" \
            --arg history_root "$MINIO_BUCKET" \
            '{
                namespace: $namespace,
                name: $name,
                spec: {
                    template: {
                        image: $image,
                        runtime: "python",
                        model: {
                            profileRef: "gpt-4o-mini-demo",
                            provider: "openai",
                            name: "gpt-4o-mini"
                        },
                        resources: {
                            requests: {
                                cpu: "100m",
                                memory: "128Mi"
                            },
                            limits: {
                                cpu: "500m",
                                memory: "256Mi"
                            }
                        }
                    },
                    scaling: {
                        minReplicas: 1,
                        maxReplicas: 1,
                        metrics: [
                            {
                                type: "QueueDepth",
                                target: "5"
                            }
                        ]
                    },
                    budget: {
                        maxTokensPerHour: 1000,
                        maxCostPerDay: 10.0,
                        action: "alert",
                        allowedModels: ["gpt-4o-mini"]
                    },
                    historyConfig: {
                        ttl: "7d",
                        backend: "s3",
                        root: $history_root,
                        credentialsSecret: "history-s3-creds",
                        recoveryMode: "resume"
                    },
                    safety: {
                        redactionMode: "monitor",
                        injectionMode: "monitor",
                        allowedPaths: ["v1/chat/completions"]
                    }
                }
            }'
    )"
    update_agent_payload="$(jq -c '{spec: .spec}' <<<"$create_agent_payload")"

    seed_desired_resource "Agent" /v1/agents "$namespace" "$DEMO_SEED_AGENT_NAME" \
        "$create_agent_payload" "$update_agent_payload" "$DEMO_LAST_AGENT_JSON"
    agent_revision="$(jq -er '.desired_revision' "$DEMO_LAST_AGENT_JSON")"

    create_task_payload="$(
        jq -nc \
            --arg namespace "$namespace" \
            --arg name "$DEMO_SEED_TASK_NAME" \
            --arg agent_ref "$DEMO_SEED_AGENT_NAME" \
            '{
                namespace: $namespace,
                name: $name,
                spec: {
                    agentRef: $agent_ref,
                    input: {
                        prompt: "Run the seeded hosted demo smoke task and report a concise status summary.",
                        configMapRef: "demo-seed-context"
                    },
                    timeout: "5m",
                    retries: 1,
                    output: {
                        type: "configmap",
                        target: "demo-seed-echo-output"
                    }
                }
            }'
    )"
    update_task_payload="$(jq -c '{spec: .spec}' <<<"$create_task_payload")"

    seed_desired_resource "AgentTask" /v1/agent-tasks "$namespace" "$DEMO_SEED_TASK_NAME" \
        "$create_task_payload" "$update_task_payload" "$DEMO_LAST_TASK_JSON"
    task_revision="$(jq -er '.desired_revision' "$DEMO_LAST_TASK_JSON")"

    create_approval_task_payload="$(
        jq -nc \
            --arg namespace "$namespace" \
            --arg name "$DEMO_SEED_APPROVAL_TASK_NAME" \
            --arg agent_ref "$DEMO_SEED_AGENT_NAME" \
            --arg approver "$DEMO_OWNER_EMAIL" \
            '{
                namespace: $namespace,
                name: $name,
                spec: {
                    agentRef: $agent_ref,
                    input: {
                        prompt: "Prepare the seeded approval demo response after a human review decision."
                    },
                    timeout: "1h",
                    retries: 0,
                    approval: {
                        required: true,
                        approvers: [$approver],
                        timeout: "1h"
                    }
                }
            }'
    )"
    update_approval_task_payload="$(jq -c '{spec: .spec}' <<<"$create_approval_task_payload")"

    seed_desired_resource "approval AgentTask" /v1/agent-tasks "$namespace" "$DEMO_SEED_APPROVAL_TASK_NAME" \
        "$create_approval_task_payload" "$update_approval_task_payload" "$DEMO_LAST_RECENT_HISTORY_JSON"
    approval_task_revision="$(jq -er '.desired_revision' "$DEMO_LAST_RECENT_HISTORY_JSON")"

    update_quota_payload="$(
        jq -nc \
            '{
                budget: {
                    maxTokensPerHour: 1500,
                    maxCostPerDay: 25.0,
                    action: "throttle",
                    allowedModels: ["gpt-4o-mini"]
                }
            }'
    )"
    quota_status="$(api_request PUT "/v1/agents/${namespace}/${DEMO_SEED_AGENT_NAME}/quota" "$DEMO_LAST_QUOTA_JSON" session "$update_quota_payload")"
    [[ "$quota_status" == "200" ]] || {
        cat "$DEMO_LAST_QUOTA_JSON" >&2 || true
        fail "failed to update seeded Agent quota (HTTP ${quota_status})"
    }
    quota_revision="$(jq -er '.desiredRevision' "$DEMO_LAST_QUOTA_JSON")"
    ok "Updated seeded Agent quota (${namespace}/${DEMO_SEED_AGENT_NAME})"

    # -------------------------------------------------------------------------
    # research-agent: Anthropic/Claude, strict sandbox, research workloads
    # -------------------------------------------------------------------------
    create_research_agent_payload="$(
        jq -nc \
            --arg namespace "$namespace" \
            --arg name "$DEMO_SEED_RESEARCH_AGENT_NAME" \
            --arg image "$ECHO_AGENT_IMAGE" \
            '{
                namespace: $namespace,
                name: $name,
                spec: {
                    template: {
                        image: $image,
                        runtime: "python",
                        model: {
                            profileRef: "claude-3-5-sonnet-demo",
                            provider: "anthropic",
                            name: "claude-3-5-sonnet-latest",
                            secretRef: "anthropic-credentials"
                        },
                        resources: {
                            requests: { cpu: "250m", memory: "256Mi" },
                            limits:   { cpu: "1",    memory: "512Mi" }
                        },
                        securityContext: {
                            sandboxLevel: "strict",
                            allowedEndpoints: ["v1/messages"]
                        }
                    },
                    budget: {
                        maxTokensPerHour: 5000,
                        maxCostPerDay: 50.0,
                        action: "throttle",
                        allowedModels: ["claude-3-5-sonnet-latest"]
                    }
                }
            }'
    )"
    update_research_agent_payload="$(jq -c '{spec: .spec}' <<<"$create_research_agent_payload")"

    seed_desired_resource "Agent (research)" /v1/agents "$namespace" "$DEMO_SEED_RESEARCH_AGENT_NAME" \
        "$create_research_agent_payload" "$update_research_agent_payload" "$DEMO_LAST_AGENT_JSON"
    research_agent_revision="$(jq -er '.desired_revision' "$DEMO_LAST_AGENT_JSON")"

    create_weekly_summary_payload="$(
        jq -nc \
            --arg namespace "$namespace" \
            --arg name "$DEMO_SEED_WEEKLY_SUMMARY_TASK" \
            --arg agent_ref "$DEMO_SEED_RESEARCH_AGENT_NAME" \
            '{
                namespace: $namespace,
                name: $name,
                spec: {
                    agentRef: $agent_ref,
                    input: {
                        prompt: "Compile a concise weekly summary of AI infrastructure industry news, focusing on Kubernetes-native workload orchestration and cost efficiency trends."
                    },
                    timeout: "15m",
                    retries: 2,
                    output: {
                        type: "configmap",
                        target: "research-weekly-output"
                    }
                }
            }'
    )"
    update_weekly_summary_payload="$(jq -c '{spec: .spec}' <<<"$create_weekly_summary_payload")"

    seed_desired_resource "AgentTask (weekly-summary)" /v1/agent-tasks "$namespace" "$DEMO_SEED_WEEKLY_SUMMARY_TASK" \
        "$create_weekly_summary_payload" "$update_weekly_summary_payload" "$DEMO_LAST_TASK_JSON"

    create_competitor_task_payload="$(
        jq -nc \
            --arg namespace "$namespace" \
            --arg name "$DEMO_SEED_COMPETITOR_TASK" \
            --arg agent_ref "$DEMO_SEED_RESEARCH_AGENT_NAME" \
            --arg approver "$DEMO_OWNER_EMAIL" \
            '{
                namespace: $namespace,
                name: $name,
                spec: {
                    agentRef: $agent_ref,
                    input: {
                        prompt: "Analyse public pricing pages and changelog announcements for the top three competitors. Summarise positioning changes since last quarter."
                    },
                    timeout: "30m",
                    retries: 1,
                    approval: {
                        required: true,
                        approvers: [$approver],
                        timeout: "2h"
                    },
                    output: {
                        type: "secret",
                        target: "competitor-analysis-output"
                    }
                }
            }'
    )"
    update_competitor_task_payload="$(jq -c '{spec: .spec}' <<<"$create_competitor_task_payload")"

    seed_desired_resource "AgentTask (competitor-analysis)" /v1/agent-tasks "$namespace" "$DEMO_SEED_COMPETITOR_TASK" \
        "$create_competitor_task_payload" "$update_competitor_task_payload" "$DEMO_LAST_TASK_JSON"

    update_quota_payload="$(
        jq -nc \
            '{
                budget: {
                    maxTokensPerHour: 5000,
                    maxCostPerDay: 50.0,
                    action: "throttle",
                    allowedModels: ["claude-3-5-sonnet-latest"]
                }
            }'
    )"
    quota_status="$(api_request PUT "/v1/agents/${namespace}/${DEMO_SEED_RESEARCH_AGENT_NAME}/quota" "$DEMO_LAST_QUOTA_JSON" session "$update_quota_payload")"
    [[ "$quota_status" == "200" ]] || {
        cat "$DEMO_LAST_QUOTA_JSON" >&2 || true
        fail "failed to update research-agent quota (HTTP ${quota_status})"
    }
    research_quota_revision="$(jq -er '.desiredRevision' "$DEMO_LAST_QUOTA_JSON")"
    ok "Updated research-agent quota (${namespace}/${DEMO_SEED_RESEARCH_AGENT_NAME})"

    # -------------------------------------------------------------------------
    # code-assistant: OpenAI GPT-4.1, code review and test generation
    # -------------------------------------------------------------------------
    create_code_agent_payload="$(
        jq -nc \
            --arg namespace "$namespace" \
            --arg name "$DEMO_SEED_CODE_AGENT_NAME" \
            --arg image "$ECHO_AGENT_IMAGE" \
            '{
                namespace: $namespace,
                name: $name,
                spec: {
                    template: {
                        image: $image,
                        runtime: "node",
                        model: {
                            profileRef: "gpt-4.1-demo",
                            provider: "openai",
                            name: "gpt-4.1",
                            secretRef: "openai-credentials"
                        },
                        resources: {
                            requests: { cpu: "500m", memory: "512Mi" },
                            limits:   { cpu: "2",    memory: "1Gi" }
                        },
                        securityContext: {
                            sandboxLevel: "basic",
                            allowedEndpoints: ["v1/chat/completions", "v1/responses"]
                        }
                    },
                    budget: {
                        maxTokensPerHour: 8000,
                        maxCostPerDay: 30.0,
                        action: "alert",
                        allowedModels: ["gpt-4.1"]
                    }
                }
            }'
    )"
    update_code_agent_payload="$(jq -c '{spec: .spec}' <<<"$create_code_agent_payload")"

    seed_desired_resource "Agent (code-assistant)" /v1/agents "$namespace" "$DEMO_SEED_CODE_AGENT_NAME" \
        "$create_code_agent_payload" "$update_code_agent_payload" "$DEMO_LAST_AGENT_JSON"
    code_agent_revision="$(jq -er '.desired_revision' "$DEMO_LAST_AGENT_JSON")"

    create_code_review_payload="$(
        jq -nc \
            --arg namespace "$namespace" \
            --arg name "$DEMO_SEED_CODE_REVIEW_TASK" \
            --arg agent_ref "$DEMO_SEED_CODE_AGENT_NAME" \
            '{
                namespace: $namespace,
                name: $name,
                spec: {
                    agentRef: $agent_ref,
                    input: {
                        prompt: "Review the diff in the attached ConfigMap for security vulnerabilities, logic errors, and adherence to Go idioms. Produce a structured report with severity ratings.",
                        configMapRef: "code-review-context"
                    },
                    timeout: "10m",
                    retries: 0,
                    output: {
                        type: "configmap",
                        target: "code-review-output"
                    }
                }
            }'
    )"
    update_code_review_payload="$(jq -c '{spec: .spec}' <<<"$create_code_review_payload")"

    seed_desired_resource "AgentTask (code-review-main)" /v1/agent-tasks "$namespace" "$DEMO_SEED_CODE_REVIEW_TASK" \
        "$create_code_review_payload" "$update_code_review_payload" "$DEMO_LAST_TASK_JSON"

    create_test_gen_payload="$(
        jq -nc \
            --arg namespace "$namespace" \
            --arg name "$DEMO_SEED_TEST_GEN_TASK" \
            --arg agent_ref "$DEMO_SEED_CODE_AGENT_NAME" \
            --arg approver "$DEMO_OWNER_EMAIL" \
            '{
                namespace: $namespace,
                name: $name,
                spec: {
                    agentRef: $agent_ref,
                    input: {
                        prompt: "Generate table-driven unit tests for the functions listed in the attached ConfigMap. Aim for 80%+ branch coverage. Write tests in Go using the standard testing package.",
                        configMapRef: "test-gen-context"
                    },
                    timeout: "20m",
                    retries: 1,
                    approval: {
                        required: true,
                        approvers: [$approver],
                        timeout: "4h"
                    },
                    output: {
                        type: "configmap",
                        target: "generated-tests-output"
                    }
                }
            }'
    )"
    update_test_gen_payload="$(jq -c '{spec: .spec}' <<<"$create_test_gen_payload")"

    seed_desired_resource "AgentTask (generate-test-coverage)" /v1/agent-tasks "$namespace" "$DEMO_SEED_TEST_GEN_TASK" \
        "$create_test_gen_payload" "$update_test_gen_payload" "$DEMO_LAST_TASK_JSON"

    update_quota_payload="$(
        jq -nc \
            '{
                budget: {
                    maxTokensPerHour: 8000,
                    maxCostPerDay: 30.0,
                    action: "alert",
                    allowedModels: ["gpt-4.1"]
                }
            }'
    )"
    quota_status="$(api_request PUT "/v1/agents/${namespace}/${DEMO_SEED_CODE_AGENT_NAME}/quota" "$DEMO_LAST_QUOTA_JSON" session "$update_quota_payload")"
    [[ "$quota_status" == "200" ]] || {
        cat "$DEMO_LAST_QUOTA_JSON" >&2 || true
        fail "failed to update code-assistant quota (HTTP ${quota_status})"
    }
    code_quota_revision="$(jq -er '.desiredRevision' "$DEMO_LAST_QUOTA_JSON")"
    ok "Updated code-assistant quota (${namespace}/${DEMO_SEED_CODE_AGENT_NAME})"

    # -------------------------------------------------------------------------
    # Wait for all resources to reach applied state
    # -------------------------------------------------------------------------
    if wait_for_owner_resource_applied "/v1/agents/${namespace}/${DEMO_SEED_AGENT_NAME}" "$DEMO_LAST_AGENT_JSON" "$quota_revision" 12 5 \
        && wait_for_owner_resource_applied "/v1/agent-tasks/${namespace}/${DEMO_SEED_TASK_NAME}" "$DEMO_LAST_TASK_JSON" "$task_revision" 12 5 \
        && wait_for_owner_resource_applied "/v1/agent-tasks/${namespace}/${DEMO_SEED_APPROVAL_TASK_NAME}" "$DEMO_LAST_RECENT_HISTORY_JSON" "$approval_task_revision" 12 5; then
        ok "Seeded demo resources are visible and synced"
    else
        warn "Seeded demo resources are visible, but hosted sync did not report applied before the short wait expired"
    fi

    # Best-effort waits for additional agents (non-fatal if they lag)
    wait_for_owner_resource_applied "/v1/agents/${namespace}/${DEMO_SEED_RESEARCH_AGENT_NAME}" "$DEMO_LAST_AGENT_JSON" "$research_agent_revision" 8 5 \
        || warn "research-agent not yet applied — operator may still be syncing"
    wait_for_owner_resource_applied "/v1/agents/${namespace}/${DEMO_SEED_CODE_AGENT_NAME}" "$DEMO_LAST_AGENT_JSON" "$code_agent_revision" 8 5 \
        || warn "code-assistant not yet applied — operator may still be syncing"

    info "Seeded Agent revision: ${agent_revision}; quota revision: ${quota_revision}"
}

ensure_demo_paths

for cmd in docker kind kubectl helm jq tar curl npm cargo python3; do
    require_command "$cmd"
done

info "Step 1: ensure hosted demo stack is up"
bash "$DEMO_ROOT_DIR/scripts/demo/up.sh"

info "Step 2: establish owner session"
ensure_demo_owner_session

info "Step 3: request and download canonical bootstrap bundle"
reset_demo_bundle_state
request_bootstrap_bundle_metadata
download_bootstrap_bundle
extract_bootstrap_bundle

ACTIVE_NAMESPACE="$(jq -er '.namespace' "$DEMO_BUNDLE_METADATA_JSON")"
RELEASE_NAME="$(jq -er '.helm_release_name' "$DEMO_BUNDLE_METADATA_JSON")"
EXPECTED_CLUSTER_NAME="$(jq -er '.cluster_name' "$DEMO_BUNDLE_METADATA_JSON")"
CHART_PATH="$(bootstrap_bundle_chart_path)"
VALUES_PATH="$(bootstrap_bundle_values_path)"
README_PATH="$(bootstrap_bundle_readme_path)"

[[ -f "$CHART_PATH/Chart.yaml" ]] || fail "bootstrap chart directory is missing (${CHART_PATH})"
[[ -f "$VALUES_PATH" ]] || fail "generated values file is missing (${VALUES_PATH})"
[[ -f "$README_PATH" ]] || fail "bundle README is missing (${README_PATH})"

info "Step 4: build and load the chart's operator image"
build_and_load_demo_operator_image

info "Step 5: stop the host-run lab operator before bundle install"
stop_lab_operator_for_demo

info "Step 6: install the extracted bootstrap bundle"
helm upgrade --install "$RELEASE_NAME" "$CHART_PATH" \
    --namespace "$ACTIVE_NAMESPACE" \
    --create-namespace \
    -f "$VALUES_PATH"
# Reissued bundles rotate the control-plane credential in the Helm secret.
# Restart the operator so its env picks up the new secret value before health checks.
kubectl rollout restart deployment/hiveplane-operator -n "$ACTIVE_NAMESPACE"
kubectl rollout status deployment/hiveplane-operator -n "$ACTIVE_NAMESPACE" --timeout=240s

info "Step 7: wait for owner-visible cluster health"
wait_for_current_cluster_healthy "$EXPECTED_CLUSTER_NAME" "$ACTIVE_NAMESPACE" "$RELEASE_NAME" 150 2 \
    || fail "cluster never became healthy at /v1/clusters/current"

ok "Cluster registration is healthy for ${EXPECTED_CLUSTER_NAME}"

info "Step 8: create owner-visible demo data"
seed_llm_catalog "$DEMO_SEED_RESOURCE_NAMESPACE"
seed_demo_data "$DEMO_SEED_RESOURCE_NAMESPACE"

echo ""
echo "========================================="
echo "  Hiveplane Demo Seed Complete"
echo "========================================="
info "Owner email:   ${DEMO_OWNER_EMAIL}"
info "Bundle root:   $(current_bootstrap_bundle_root)"
info "Bundle README: ${README_PATH}"
info "Namespace:     ${ACTIVE_NAMESPACE}"
info "Agents:        ${DEMO_SEED_AGENT_NAME}, ${DEMO_SEED_RESEARCH_AGENT_NAME}, ${DEMO_SEED_CODE_AGENT_NAME}"
info "Tasks:         ${DEMO_SEED_TASK_NAME}, ${DEMO_SEED_APPROVAL_TASK_NAME}, ${DEMO_SEED_WEEKLY_SUMMARY_TASK}, ${DEMO_SEED_COMPETITOR_TASK}, ${DEMO_SEED_CODE_REVIEW_TASK}, ${DEMO_SEED_TEST_GEN_TASK}"
info "Release:       ${RELEASE_NAME}"
info "Cluster health route: ${DEMO_API_BASE_URL}/v1/clusters/current"
echo ""
