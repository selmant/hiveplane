#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"

LAB_UP=0

cleanup() {
    if [[ "${LAB_UP}" -eq 1 ]]; then
        bash "${REPO_ROOT}/scripts/lab/down.sh"
    fi
}
trap cleanup EXIT

bash "${REPO_ROOT}/scripts/lab/up.sh"
LAB_UP=1

bash "${REPO_ROOT}/scripts/lab/smoke.sh"
bash "${REPO_ROOT}/scripts/lab/e2e.sh"

bash "${REPO_ROOT}/scripts/lab/down.sh"
LAB_UP=0
trap - EXIT
