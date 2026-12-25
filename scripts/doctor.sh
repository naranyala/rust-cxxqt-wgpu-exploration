#!/usr/bin/env bash
# A quick "doctor" that prints actionable hints for this project's toolchain.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

./scripts/check-requirements.sh || true

echo
echo "== Project-specific notes =="
if ! command -v qmake >/dev/null && ! command -v qmake6 >/dev/null && ! command -v qmake-qt6 >/dev/null; then
  echo "- cxx-qt-build needs Qt. Ensure qmake is on PATH (Qt 6 preferred)."
  echo "  On Ubuntu/Debian: sudo apt-get install qt6-base-dev qt6-declarative-dev qml6-module-qtquick"
  echo "  On Fedora:        sudo dnf install qt6-qtbase-devel qt6-qtdeclarative-devel"
  echo "- You can also set QMAKE=/path/to/qmake6 before building."
fi

echo "- After installing Qt, try: source ./scripts/env.sh && cargo build"
echo "- To validate wgpu without Qt: cargo run --bin wgpu_probe"
