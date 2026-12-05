#!/usr/bin/env bash
set -euo pipefail

# Build and start RustFS (docker-compose.yml) together with mydal-web
# (docker-compose.web.yml) in detached mode.
# Seeds ./local-docker-config from ./examples/config (without overwriting existing
# files) when using the default MYDAL_CONFIG_DIR.
# Override MYDAL_CONFIG_DIR / MYDAL_WEB_LOGIN_PASSWORD / MYDAL_WEB_PORT /
# RUSTFS_PORT / RUSTFS_CONSOLE_PORT via env vars, or pass extra flags to
# `docker compose up`.

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

export MYDAL_CONFIG_DIR="${MYDAL_CONFIG_DIR:-./local-docker-config}"
export MYDAL_WEB_LOGIN_PASSWORD="${MYDAL_WEB_LOGIN_PASSWORD:-change-me}"
export MYDAL_WEB_PORT="${MYDAL_WEB_PORT:-3000}"

if [[ "$MYDAL_CONFIG_DIR" == "./local-docker-config" && -d "./examples/config" ]]; then
    mkdir -p "$MYDAL_CONFIG_DIR"
    for src in ./examples/config/*; do
        [[ -f "$src" ]] || continue
        dest="$MYDAL_CONFIG_DIR/$(basename "$src")"
        if [[ ! -e "$dest" ]]; then
            cp "$src" "$dest"
        fi
    done
fi

docker compose -f docker-compose.yml -f docker-compose.web.yml up -d --build "$@"

echo ""
echo "mydal-web is running in the background."
echo "  Web URL:    http://localhost:${MYDAL_WEB_PORT}"
echo "  Password:   ${MYDAL_WEB_LOGIN_PASSWORD}"
echo "  Config dir: ${MYDAL_CONFIG_DIR} -> /config"
