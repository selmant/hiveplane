#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"

cd "${REPO_ROOT}"

npm --prefix apps/hiveplane-web run typecheck
npm --prefix apps/hiveplane-web run lint
npm --prefix apps/hiveplane-web run format:check
npm --prefix apps/hiveplane-web run test
npm --prefix apps/hiveplane-web run build
