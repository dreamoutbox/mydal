#!/usr/bin/env bash
set -euo pipefail

# Run mydal-web locally via cargo with sensible dev defaults.
# Override any setting via environment variables or pass extra flags to mydal-web.

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

export MYDAL_WEB_LOGIN_PASSWORD="${MYDAL_WEB_LOGIN_PASSWORD:-change-me}"
export MYDAL_CONFIG_DIR="${MYDAL_CONFIG_DIR:-./localtest}"
export MYDAL_WEB_LISTEN="${MYDAL_WEB_LISTEN:-127.0.0.1:3000}"
export RUST_LOG="${RUST_LOG:-mydal_web=info,mydal_core=info}"

exec cargo run --bin mydal-web -- \
    --config-dir "$MYDAL_CONFIG_DIR" \
    --listen "$MYDAL_WEB_LISTEN" \
    "$@"
