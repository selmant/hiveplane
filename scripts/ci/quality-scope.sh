#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"

declare -a RULE_STATUSES=()
declare -a RULE_REASONS=()
declare -a RULE_PATTERNS=()
declare -a RULE_MATCH_KINDS=()

add_rule() {
  RULE_STATUSES+=("$1")
  RULE_REASONS+=("$2")
  RULE_PATTERNS+=("$3")
  RULE_MATCH_KINDS+=("$4")
}

init_rules() {
  add_rule "EXCLUDED" "local-agent-state" ".claude/" "prefix"
  add_rule "EXCLUDED" "planning-artifacts" ".planning/" "prefix"
  add_rule "EXCLUDED" "rust-build-output" "target/" "prefix"
  add_rule "EXCLUDED" "local-test-output" "test-results/" "prefix"
  add_rule "EXCLUDED" "web-dependencies" "apps/hiveplane-web/node_modules/" "prefix"
  add_rule "EXCLUDED" "web-build-output" "apps/hiveplane-web/dist/" "prefix"
  add_rule "EXCLUDED" "web-test-output" "apps/hiveplane-web/test-results/" "prefix"
  add_rule "EXCLUDED" "browser-report-output" "apps/hiveplane-web/playwright-report/" "prefix"
  add_rule "EXCLUDED" "scenario-render-output" "scenarios/" "prefix"

  add_rule "IN_SCOPE" "repo-root-config" ".gitignore" "exact"
  add_rule "IN_SCOPE" "repo-root-config" ".dockerignore" "exact"
  add_rule "IN_SCOPE" "repo-automation" ".github/" "prefix"
  add_rule "IN_SCOPE" "cargo-workspace-manifest" "Cargo.toml" "exact"
  add_rule "IN_SCOPE" "cargo-lockfile" "Cargo.lock" "exact"
  add_rule "IN_SCOPE" "repo-readme" "README.md" "exact"
  add_rule "IN_SCOPE" "demo-guide" "DEMO.md" "exact"
  add_rule "IN_SCOPE" "lab-guide" "LAB.md" "exact"
  add_rule "IN_SCOPE" "playwright-guide" "PLAYWRIGHT-E2E.md" "exact"
  add_rule "IN_SCOPE" "repo-license" "LICENSE" "exact"
  add_rule "IN_SCOPE" "repo-quality-policy" "QUALITY.md" "exact"
  add_rule "IN_SCOPE" "repo-docs" "docs/" "prefix"
  add_rule "IN_SCOPE" "rust-workspace" "crates/" "prefix"
  add_rule "IN_SCOPE" "web-catalog-source" "apps/hiveplane-web/tests/catalog/" "prefix"
  add_rule "IN_SCOPE" "web-workspace" "apps/hiveplane-web/" "prefix"
  add_rule "IN_SCOPE" "deploy-assets" "deploy/" "prefix"
  add_rule "IN_SCOPE" "examples" "examples/" "prefix"
  add_rule "IN_SCOPE" "repo-scripts" "scripts/" "prefix"
}

normalize_path() {
  local path="$1"

  if [[ "${path}" == "${REPO_ROOT}/"* ]]; then
    path="${path#"${REPO_ROOT}/"}"
  fi

  while [[ "${path}" == ./* ]]; do
    path="${path#./}"
  done

  if [[ "${path}" != "/" ]]; then
    path="${path%/}"
  fi

  printf '%s\n' "${path}"
}

matches_rule() {
  local path="$1"
  local pattern="$2"
  local match_kind="$3"

  case "${match_kind}" in
    exact)
      [[ "${path}" == "${pattern}" ]]
      ;;
    prefix)
      [[ "${path}" == "${pattern}"* ]] || [[ "${path}/" == "${pattern}" ]]
      ;;
    *)
      printf 'Unknown rule match kind: %s\n' "${match_kind}" >&2
      return 1
      ;;
  esac
}

classify_path() {
  local input_path="$1"
  local normalized_path
  local index

  normalized_path="$(normalize_path "${input_path}")"

  for index in "${!RULE_PATTERNS[@]}"; do
    if matches_rule \
      "${normalized_path}" \
      "${RULE_PATTERNS[${index}]}" \
      "${RULE_MATCH_KINDS[${index}]}"
    then
      printf '%s %s %s\n' \
        "${RULE_STATUSES[${index}]}" \
        "${RULE_REASONS[${index}]}" \
        "${normalized_path}"
      return 0
    fi
  done

  return 1
}

list_rules() {
  local index

  for index in "${!RULE_PATTERNS[@]}"; do
    printf '%s %s %s\n' \
      "${RULE_STATUSES[${index}]}" \
      "${RULE_REASONS[${index}]}" \
      "${RULE_PATTERNS[${index}]}"
  done
}

audit_tracked_files() {
  local path
  local result
  local status
  local tracked_count=0
  local in_scope_count=0
  local excluded_count=0
  local failures=0

  while IFS= read -r -d '' path; do
    tracked_count=$((tracked_count + 1))

    if ! result="$(classify_path "${path}")"; then
      printf 'UNCLASSIFIED %s\n' "${path}" >&2
      failures=$((failures + 1))
      continue
    fi

    status="${result%% *}"
    case "${status}" in
      IN_SCOPE)
        in_scope_count=$((in_scope_count + 1))
        ;;
      EXCLUDED)
        excluded_count=$((excluded_count + 1))
        ;;
    esac
  done < <(git -C "${REPO_ROOT}" ls-files -z)

  if (( failures > 0 )); then
    printf 'AUDIT_FAILED tracked=%d unclassified=%d\n' "${tracked_count}" "${failures}" >&2
    return 1
  fi

  printf 'AUDIT_OK tracked=%d in-scope=%d excluded=%d\n' \
    "${tracked_count}" \
    "${in_scope_count}" \
    "${excluded_count}"
}

usage() {
  cat <<'EOF'
Usage:
  bash scripts/ci/quality-scope.sh list
  bash scripts/ci/quality-scope.sh audit
  bash scripts/ci/quality-scope.sh classify <path>
EOF
}

main() {
  local command="${1:-}"

  init_rules

  case "${command}" in
    list)
      if (( $# != 1 )); then
        usage >&2
        return 1
      fi
      list_rules
      ;;
    audit)
      if (( $# != 1 )); then
        usage >&2
        return 1
      fi
      audit_tracked_files
      ;;
    classify)
      if (( $# != 2 )); then
        usage >&2
        return 1
      fi
      if ! classify_path "$2"; then
        printf 'UNCLASSIFIED unknown %s\n' "$(normalize_path "$2")" >&2
        return 1
      fi
      ;;
    *)
      usage >&2
      return 1
      ;;
  esac
}

main "$@"
