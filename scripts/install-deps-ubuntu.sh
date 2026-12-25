#!/usr/bin/env bash
# Install/print dependency installation commands for Ubuntu/Debian.
# Run with --apply to actually install (requires sudo).
set -euo pipefail

APPLY=0
if [ "${1:-}" = "--apply" ]; then
  APPLY=1
fi

run() {
  echo "+ $*"
  if [ "$APPLY" -eq 1 ]; then
    eval "$@"
  fi
}

echo "This script prepares dependencies for Rust + CXX-Qt (Qt 6) + wgpu on Ubuntu/Debian."
if [ "$APPLY" -ne 1 ]; then
  echo "Dry-run mode (no changes). Re-run with: $0 --apply"
  echo
fi

# Base build tools
run "sudo apt-get update"
run "sudo apt-get install -y build-essential pkg-config cmake git curl"

# Qt 6 (QML/Quick) - needed by cxx-qt examples and this project
run "sudo apt-get install -y qt6-base-dev qt6-declarative-dev qt6-declarative-dev-tools qml6-module-qtquick qml6-module-qtquick-controls qml6-module-qtquick-window"

# wgpu backends (Vulkan + GL)
run "sudo apt-get install -y libvulkan1 vulkan-tools mesa-vulkan-drivers mesa-utils libgl1-mesa-dev"

# Rust (if missing)
if ! command -v cargo >/dev/null 2>&1; then
  echo
  echo "# Rust toolchain (rustup)"
  run "curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y"
  echo "# After install, run: source \"$HOME/.cargo/env\""
fi

echo
echo "Done. Next steps:"
echo "  1. source \"\$HOME/.cargo/env\"   # if rustup was just installed"
echo "  2. ./scripts/check-requirements.sh"
echo "  3. ./scripts/build.sh"
