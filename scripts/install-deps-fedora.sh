#!/usr/bin/env bash
# Install/print dependency installation commands for Fedora.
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

echo "This script prepares dependencies for Rust + CXX-Qt (Qt 6) + wgpu on Fedora."
if [ "$APPLY" -ne 1 ]; then
  echo "Dry-run mode (no changes). Re-run with: $0 --apply"
  echo
fi

run "sudo dnf install -y gcc gcc-c++ make cmake pkgconf-pkg-config git curl"

# Qt 6
run "sudo dnf install -y qt6-qtbase-devel qt6-qtdeclarative-devel qt6-qtquickcontrols2-devel"

# Vulkan / GL for wgpu
run "sudo dnf install -y vulkan-loader vulkan-tools mesa-vulkan-drivers mesa-libGL-devel glxinfo"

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
