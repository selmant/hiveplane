#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"

cd "${REPO_ROOT}"

run_s3_tests="${HIVEPLANE_HISTORY_S3_TESTS:-0}"

if [[ "${1:-}" == "--with-s3-history" ]]; then
    run_s3_tests=1
elif [[ "${1:-}" == "--help" ]]; then
    cat <<'EOF'
Usage: bash scripts/ci/test.sh [--with-s3-history]

Default behavior:
  - Runs the fast-tier deterministic CLI, operator, proxy, and history suites.
  - Skips container-backed S3 history tests.

Opt-in S3 history coverage:
  - pass --with-s3-history, or
  - set HIVEPLANE_HISTORY_S3_TESTS=1
EOF
    exit 0
elif [[ $# -gt 0 ]]; then
    echo "Unknown argument: ${1}" >&2
    exit 1
fi

echo "==> Running CLI regression suite..."
cargo test -p hiveplane-cli --bin hivectl

echo "==> Running operator regression suite..."
operator_test_count="$(
    cargo test -p hiveplane-operator --lib -- --list \
        | awk '/: test$/ {count++} END {print count+0}'
)"
if [[ "$operator_test_count" -eq 0 ]]; then
    echo "ERROR: operator lib test discovery returned zero tests" >&2
    exit 1
fi
echo "==> Operator lib tests discovered: ${operator_test_count}"
cargo test -p hiveplane-operator --lib

echo "==> Running proxy regression suite..."
proxy_lib_test_count="$(
    cargo test -p hiveplane-proxy --lib -- --list \
        | awk '/: test$/ {count++} END {print count+0}'
)"
if [[ "$proxy_lib_test_count" -eq 0 ]]; then
    echo "ERROR: proxy lib test discovery returned zero tests" >&2
    exit 1
fi
echo "==> Proxy lib tests discovered: ${proxy_lib_test_count}"
cargo test -p hiveplane-proxy --lib

proxy_integration_test_count="$(
    cargo test -p hiveplane-proxy --tests -- --list \
        | awk '/: test$/ {count++} END {print count+0}'
)"
if [[ "$proxy_integration_test_count" -eq 0 ]]; then
    echo "ERROR: proxy integration test discovery returned zero tests" >&2
    exit 1
fi
echo "==> Proxy integration tests discovered: ${proxy_integration_test_count}"
cargo test -p hiveplane-proxy --tests

if [[ "${run_s3_tests}" == "1" || "${run_s3_tests,,}" == "true" || "${run_s3_tests,,}" == "yes" ]]; then
    echo "==> Running history suite with container-backed S3 tests enabled..."
    HIVEPLANE_HISTORY_S3_TESTS=1 cargo test -p hiveplane-history --lib
else
    echo "==> Running deterministic history suite (S3 container tests disabled)..."
    cargo test -p hiveplane-history --lib
    echo "==> Skipped container-backed S3 tests (set HIVEPLANE_HISTORY_S3_TESTS=1 or pass --with-s3-history to enable)."
fi
