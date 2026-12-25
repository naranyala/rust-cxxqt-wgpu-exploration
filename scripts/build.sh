#!/usr/bin/env bash
# Build the project.
#   --release              optimized build
#   --no-qt                build without CXX-Qt/QML (wgpu probe only)
#   --jobs N               passed to cargo
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

MODE="debug"
CARGO_ARGS=()
NO_QT=0

while [ $# -gt 0 ]; do
  case "$1" in
    --release) MODE="release"; CARGO_ARGS+=("--release"); shift ;;
    --no-qt)   NO_QT=1; shift ;;
    --jobs|-j) CARGO_ARGS+=("-j" "$2"); shift 2 ;;
    -h|--help)
      echo "Usage: $0 [--release] [--no-qt] [--jobs N]"
      exit 0
      ;;
    *)
      echo "Unknown arg: $1" >&2
      exit 2
      ;;
  esac
done

echo "==> Checking basic tools"
command -v cargo >/dev/null || { echo "cargo not found. Install Rust via rustup."; exit 1; }

if [ "$NO_QT" -eq 1 ]; then
  echo "==> Building ($MODE, without qt-ui feature)"
  cargo build "${CARGO_ARGS[@]}" --no-default-features --bin wgpu_probe
  echo
  echo "Build complete."
  echo "Binary: target/${MODE}/wgpu_probe"
  exit 0
fi

# Auto-detect Qt env (inspired by ../rust-cxxqt-clock-and-calendar scripts)
# shellcheck source=/dev/null
source "$ROOT/scripts/env.sh"

echo "==> Building ($MODE)"
cargo build "${CARGO_ARGS[@]}"

echo
echo "Build complete."
if [ "$MODE" = "release" ]; then
  echo "Binary: target/release/rust-cxxqt-wgpu-exploration"
else
  echo "Binary: target/debug/rust-cxxqt-wgpu-exploration"
fi
