#!/usr/bin/env bash
set -euo pipefail

# --version succeeds even when Hardened Runtime prevents V8 from starting.
deno="${1:?Pass the path to the bundled deno executable}"
export DENO_NO_UPDATE_CHECK=1
cache="$(mktemp -d "${TMPDIR:-/tmp}/dabbler-deno.XXXXXX")"
trap 'rm -rf "$cache"' EXIT

if ! result="$(DENO_DIR="$cache" "$deno" run --no-config --no-lock --cached-only - <<< 'console.log(6 * 7)')" || [[ "$result" != 42 ]]; then
  echo "ERROR: Bundled Deno cannot execute JavaScript. Check its allow-jit entitlement." >&2
  exit 1
fi
echo "Bundled Deno executed JavaScript successfully."
