#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"

usage() {
  cat <<'EOF'
Usage:
  bash scripts/ci/quality.sh
  bash scripts/ci/quality.sh --list-scope
  bash scripts/ci/quality.sh --scope-only
  bash scripts/ci/quality.sh --surface assets
  bash scripts/ci/quality.sh --surface rust
  bash scripts/ci/quality.sh --surface web

Status lines:
  [pass] assets
  [pass] rust
  [pass] web
  [fail] assets

Summary:
  repo-quality: PASS
  repo-quality: FAIL
EOF
}

run_surface() {
  local surface="$1"

  case "${surface}" in
    assets)
      bash "${REPO_ROOT}/scripts/ci/quality-assets.sh"
      ;;
    rust)
      bash "${REPO_ROOT}/scripts/ci/quality-rust.sh"
      ;;
    web)
      bash "${REPO_ROOT}/scripts/ci/quality-web.sh"
      ;;
    *)
      printf 'Unknown surface: %s\n' "${surface}" >&2
      return 1
      ;;
  esac
}

main() {
  local overall_status=0
  local surface=""
  declare -a selected_surfaces=()

  cd "${REPO_ROOT}"

  case "${1:-}" in
    "")
      if (( $# != 0 )); then
        usage >&2
        return 1
      fi
      selected_surfaces=(assets rust web)
      ;;
    --list-scope)
      if (( $# != 1 )); then
        usage >&2
        return 1
      fi
      bash "${REPO_ROOT}/scripts/ci/quality-scope.sh" list
      return 0
      ;;
    --scope-only)
      if (( $# != 1 )); then
        usage >&2
        return 1
      fi
      selected_surfaces=(assets)
      ;;
    --surface)
      if (( $# != 2 )); then
        usage >&2
        return 1
      fi
      surface="$2"
      case "${surface}" in
        assets|rust|web)
          selected_surfaces=("${surface}")
          ;;
        *)
          usage >&2
          return 1
          ;;
      esac
      ;;
    *)
      usage >&2
      return 1
      ;;
  esac

  for surface in "${selected_surfaces[@]}"; do
    if run_surface "${surface}"; then
      printf '[pass] %s\n' "${surface}"
    else
      printf '[fail] %s\n' "${surface}"
      overall_status=1
    fi
  done

  if (( overall_status == 0 )); then
    echo 'repo-quality: PASS'
  else
    echo 'repo-quality: FAIL'
  fi

  return "${overall_status}"
}

main "$@"
