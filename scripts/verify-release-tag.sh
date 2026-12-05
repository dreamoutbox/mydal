#!/usr/bin/env bash
set -euo pipefail

TAG="${1:-}"
if [[ -z "$TAG" ]]; then
    echo "Usage: $0 <git-tag>" >&2
    exit 1
fi

TAG_VERSION="${TAG#v}"
if [[ "$TAG_VERSION" == "$TAG" ]]; then
    echo "Expected tag starting with 'v', got '$TAG'" >&2
    exit 1
fi

CRATE_VERSION="$(
    awk '
        /^\[workspace\.package\]/ { in_section = 1; next }
        /^\[/ { in_section = 0 }
        in_section && /^version[[:space:]]*=/ {
            gsub(/.*=[[:space:]]*"/, "")
            gsub(/".*/, "")
            print
            exit
        }
    ' Cargo.toml
)"

if [[ -z "$CRATE_VERSION" ]]; then
    echo "Could not read workspace version from Cargo.toml" >&2
    exit 1
fi

if [[ "$TAG_VERSION" != "$CRATE_VERSION" ]]; then
    echo "Tag version '$TAG_VERSION' does not match Cargo.toml version '$CRATE_VERSION'" >&2
    exit 1
fi

echo "Verified tag '$TAG' matches workspace version '$CRATE_VERSION'."
