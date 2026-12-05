#!/usr/bin/env bash
set -euo pipefail

# Build the mydal-web Docker image.
# Override IMAGE_NAME / IMAGE_TAG via environment variables or pass extra flags to docker build.

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

IMAGE_NAME="${IMAGE_NAME:-mydal-web}"
IMAGE_TAG="${IMAGE_TAG:-latest}"

exec docker build -t "${IMAGE_NAME}:${IMAGE_TAG}" "$@" .
