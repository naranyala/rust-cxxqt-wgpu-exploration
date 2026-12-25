#!/usr/bin/env bash
# Run the app.
#   --release              run release build
#   --probe                run the headless wgpu probe (no Qt)
#   --no-qt                alias for --probe
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

RELEASE=0
PROBE=0
ARGS=()

for arg in "$@"; do
  case "$arg" in
    --release) RELEASE=1 ;;
    --probe|--no-qt) PROBE=1 ;;
    --) shift; ARGS+=("$@"); break ;;
    *) ARGS+=("$arg") ;;
  esac
done

if [ "$PROBE" -eq 1 ]; then
  # wgpu probe doesn't need Qt.
  if [ "$RELEASE" -eq 1 ]; then
    exec cargo run --no-default-features --release --bin wgpu_probe -- "${ARGS[@]}"
  else
    exec cargo run --no-default-features --bin wgpu_probe -- "${ARGS[@]}"
  fi
fi

# For the Qt UI, auto-detect/export Qt env (inspired by sibling project scripts).
# shellcheck source=/dev/null
source "$ROOT/scripts/env.sh"

if [ "$RELEASE" -eq 1 ]; then
  exec cargo run --release -- "${ARGS[@]}"
else
  exec cargo run -- "${ARGS[@]}"
fi
