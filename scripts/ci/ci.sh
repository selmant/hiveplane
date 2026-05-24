#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"

cd "${REPO_ROOT}"

echo "==> Canonical CI: fast tier"
bash "${REPO_ROOT}/scripts/ci/fast.sh"

echo "==> Canonical CI: required integration tier"
bash "${REPO_ROOT}/scripts/ci/integration.sh"
