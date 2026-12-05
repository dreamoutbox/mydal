#!/usr/bin/env bash
set -euo pipefail

VERSION="${1:-}"
TARGET="${2:-}"
BIN_DIR="${3:-target/${TARGET}/release}"

if [[ -z "$VERSION" || -z "$TARGET" ]]; then
    echo "Usage: $0 <version> <target-triple> [bin-dir]" >&2
    exit 1
fi

ARTIFACT_NAME="mydal-${VERSION}-${TARGET}"
STAGE_DIR="$(mktemp -d)"
trap 'rm -rf "$STAGE_DIR"' EXIT

PKG_DIR="${STAGE_DIR}/${ARTIFACT_NAME}"
mkdir -p "$PKG_DIR" dist

if [[ "$TARGET" == *windows* ]]; then
    BIN_FILE="mydal.exe"
else
    BIN_FILE="mydal"
fi

if [[ ! -f "${BIN_DIR}/${BIN_FILE}" ]]; then
    echo "Expected compiled binary at '${BIN_DIR}/${BIN_FILE}'" >&2
    exit 1
fi

cp "${BIN_DIR}/${BIN_FILE}" "${PKG_DIR}/${BIN_FILE}"

for doc in README.md LICENSE; do
    if [[ -f "$doc" ]]; then
        cp "$doc" "${PKG_DIR}/${doc}"
    fi
done

if [[ "$TARGET" == *windows* ]]; then
    ARCHIVE_NAME="${ARTIFACT_NAME}.zip"
    if command -v 7z >/dev/null 2>&1; then
        (cd "$STAGE_DIR" && 7z a -tzip "${OLDPWD}/dist/${ARCHIVE_NAME}" "$ARTIFACT_NAME" >/dev/null)
    else
        (cd "$STAGE_DIR" && zip -rq "${OLDPWD}/dist/${ARCHIVE_NAME}" "$ARTIFACT_NAME")
    fi
else
    ARCHIVE_NAME="${ARTIFACT_NAME}.tar.gz"
    tar -C "$STAGE_DIR" -czf "dist/${ARCHIVE_NAME}" "$ARTIFACT_NAME"
fi

if command -v sha256sum >/dev/null 2>&1; then
    (cd dist && sha256sum "$ARCHIVE_NAME" > "${ARCHIVE_NAME}.sha256")
else
    (cd dist && shasum -a 256 "$ARCHIVE_NAME" > "${ARCHIVE_NAME}.sha256")
fi

echo "Packaged dist/${ARCHIVE_NAME} and dist/${ARCHIVE_NAME}.sha256"
