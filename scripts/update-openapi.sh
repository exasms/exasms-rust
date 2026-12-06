#!/usr/bin/env bash
# Downloads the ExaSMS API spec into tests/fixtures/openapi-<version>.json.
#
#   scripts/update-openapi.sh                         # from https://api.exasms.com/v1/openapi.json
#   scripts/update-openapi.sh https://host/api/v1/openapi.json
#
# Then run `cargo test`: the contract tests show what the crate must add.
# Raise API_VERSION in src/lib.rs to the new version (see AGENTS.md).
set -euo pipefail

URL="${1:-https://api.exasms.com/v1/openapi.json}"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TMP="$(mktemp)"
trap 'rm -f "$TMP"' EXIT

curl -fsS "$URL" -o "$TMP"
VERSION="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["info"]["version"])' "$TMP")"
[[ "$VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "error: no version in the spec" >&2; exit 1; }
OUT="$ROOT/tests/fixtures/openapi-$VERSION.json"
mv "$TMP" "$OUT"
trap - EXIT
echo "$OUT"
CURRENT="$(sed -n 's/^pub const API_VERSION: &str = "\(.*\)";/\1/p' "$ROOT/src/lib.rs")"
if [[ "$CURRENT" != "$VERSION" ]]; then
    echo "API_VERSION in src/lib.rs is $CURRENT; the spec is $VERSION"
fi
