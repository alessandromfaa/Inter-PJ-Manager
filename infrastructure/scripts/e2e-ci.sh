#!/bin/sh
set -eu
cd "$(dirname "$0")/../.."
export E2E_ORIGIN=http://127.0.0.1:18080
export E2E_EMAIL=admin@e2e.local
E2E_PASSWORD=$(cat secrets/e2e/admin)
export E2E_PASSWORD
if [ "${GITHUB_ACTIONS:-}" = true ]; then
  printf '::add-mask::%s\n' "$E2E_PASSWORD"
fi
exec npm --prefix frontend run e2e -- "$@"
