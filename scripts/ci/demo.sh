#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"

DEMO_UP=0

cleanup() {
    if [[ "${DEMO_UP}" -eq 1 ]]; then
        bash "${REPO_ROOT}/scripts/demo/down.sh"
    fi
}
trap cleanup EXIT

DEMO_UP=1

bash "${REPO_ROOT}/scripts/demo/up.sh"
bash "${REPO_ROOT}/scripts/demo/seed.sh"
bash "${REPO_ROOT}/scripts/demo/smoke.sh"
bash "${REPO_ROOT}/scripts/demo/e2e.sh"

bash "${REPO_ROOT}/scripts/demo/down.sh"
DEMO_UP=0
trap - EXIT
