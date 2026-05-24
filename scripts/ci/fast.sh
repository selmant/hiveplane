#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"

cd "${REPO_ROOT}"

echo "==> Running fast quality gate..."
bash "${REPO_ROOT}/scripts/ci/quality.sh"

echo "==> Running deterministic regression suite..."
bash "${REPO_ROOT}/scripts/ci/test.sh"
