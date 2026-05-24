#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"

usage() {
  cat <<'EOF'
Usage: bash scripts/ci/integration.sh [option]

Default behavior:
  - Runs the hosted API integration suite:
      cargo test -p hiveplane-api --tests

Optional integration coverage:
  --with-s3-history  Run only the MinIO-backed history integration tests.
  --runtime-lab      Run the kind-backed runtime lab gate.
  --hosted-demo      Run the hosted demo gate.
  --browser-mocked   Run the mocked Playwright browser suite.
  --help             Show this help text.
EOF
}

cd "${REPO_ROOT}"

case "${1:-}" in
  "")
    echo "==> Running hosted API integration suite..."
    cargo test -p hiveplane-api --tests
    ;;
  --with-s3-history)
    echo "==> Running history integration suite with MinIO-backed S3 tests enabled..."
    HIVEPLANE_HISTORY_S3_TESTS=1 cargo test -p hiveplane-history --lib
    ;;
  --runtime-lab)
    echo "==> Running runtime lab integration gate..."
    bash "${REPO_ROOT}/scripts/ci/e2e.sh"
    ;;
  --hosted-demo)
    echo "==> Running hosted demo integration gate..."
    bash "${REPO_ROOT}/scripts/ci/demo.sh"
    ;;
  --browser-mocked)
    echo "==> Running mocked browser integration suite..."
    npm --prefix apps/hiveplane-web run test:e2e
    ;;
  --help)
    usage
    ;;
  *)
    usage >&2
    exit 1
    ;;
esac
