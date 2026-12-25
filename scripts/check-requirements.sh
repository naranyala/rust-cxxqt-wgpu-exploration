#!/usr/bin/env bash
# Checks host requirements for building the Rust + CXX-Qt + wgpu project.
# Usage: ./scripts/check-requirements.sh

set -u

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m'

ok()   { printf "${GREEN}[OK]${NC}    %s\n" "$1"; }
warn() { printf "${YELLOW}[WARN]${NC}  %s\n" "$1"; }
fail() { printf "${RED}[MISS]${NC}  %s\n" "$1"; MISSING=1; }

MISSING=0

have() { command -v "$1" >/dev/null 2>&1; }

version_ge() {
  # returns 0 if $1 >= $2 (semver-ish, major.minor)
  local a b
  a=$(printf '%s\n' "$1" | awk -F. '{printf "%d%03d%03d\n",$1,$2,$3}')
  b=$(printf '%s\n' "$2" | awk -F. '{printf "%d%03d%03d\n",$1,$2,$3}')
  [ "$a" -ge "$b" ]
}

echo "== Rust / Cargo =="
if have rustc && have cargo; then
  RV=$(rustc --version | awk '{print $2}')
  CV=$(cargo --version | awk '{print $2}')
  ok "rustc $RV"
  ok "cargo $CV"
  if version_ge "$RV" "1.77.0"; then
    ok "rustc >= 1.77.0 (cxx-qt 0.7 compatible)"
  else
    warn "rustc $RV is older than recommended 1.77+. Consider: rustup update"
  fi
else
  fail "rustc/cargo not found. Install via https://rustup.rs"
fi

echo
echo "== C/C++ toolchain (needed by cxx / Qt build) =="
if have cc || have gcc || have clang; then
  ok "C compiler: $(command -v cc || command -v gcc || command -v clang)"
else
  fail "No C compiler found (install gcc or clang)"
fi
if have c++; then
  ok "C++ compiler: $(command -v c++)"
else
  fail "No C++ compiler found (install g++ or clang++)"
fi
if have cmake; then
  ok "cmake $(cmake --version | head -n1 | awk '{print $3}')"
else
  warn "cmake not found (recommended for some Qt/cxx builds)"
fi
if have pkg-config; then
  ok "pkg-config $(pkg-config --version)"
else
  warn "pkg-config not found (often needed to locate Qt/libs)"
fi

echo
echo "== Qt (Qt 5 or Qt 6) =="
QT_FOUND=0
if have qmake6; then
  ok "qmake6: $(qmake6 -query QT_VERSION 2>/dev/null || echo 'present')"
  QT_FOUND=1
elif have qmake-qt6; then
  ok "qmake-qt6: $(qmake-qt6 -query QT_VERSION 2>/dev/null || echo 'present')"
  QT_FOUND=1
elif have qmake; then
  QV=$(qmake -query QT_VERSION 2>/dev/null || echo "unknown")
  ok "qmake: Qt $QV"
  QT_FOUND=1
else
  fail "qmake not found. Install Qt development packages (Qt 5.15+ or Qt 6.x)"
fi

# Check common Qt modules via pkg-config when available
if have pkg-config; then
  for mod in Qt6Quick Qt6Qml Qt6Gui Qt5Quick Qt5Qml Qt5Gui; do
    if pkg-config --exists "$mod" 2>/dev/null; then
      ok "pkg-config module: $mod $(pkg-config --modversion "$mod")"
    fi
  done
fi

echo
echo "== wgpu runtime (Vulkan/Metal/DX12/GL) =="
# Linux-focused checks; macOS uses Metal (system), Windows uses DX.
if [ "$(uname -s)" = "Linux" ]; then
  if have vulkaninfo; then
    ok "vulkaninfo present ($(vulkaninfo --summary 2>/dev/null | grep -m1 'deviceName' | sed 's/.*= //') )"
  else
    warn "vulkaninfo not found. Install vulkan-tools to verify Vulkan."
  fi
  if have glxinfo; then
    ok "glxinfo present (OpenGL available)"
  else
    warn "glxinfo not found (install mesa-utils) - useful for GL fallback."
  fi
  # Check for libvulkan loader
  if ldconfig -p 2>/dev/null | grep -q libvulkan; then
    ok "libvulkan loader found"
  elif [ -f /usr/lib/libvulkan.so ] || [ -f /usr/lib64/libvulkan.so ] || [ -f /usr/lib/x86_64-linux-gnu/libvulkan.so.1 ]; then
    ok "libvulkan loader found (filesystem)"
  else
    warn "libvulkan loader not detected. Install vulkan-icd-loader / libvulkan1."
  fi
elif [ "$(uname -s)" = "Darwin" ]; then
  ok "macOS detected - Metal is provided by the system"
else
  warn "Non-Linux/macOS platform: ensure a wgpu-compatible GPU backend is installed"
fi

echo
echo "== Optional helpers =="
for tool in git ninja mold lld; do
  if have "$tool"; then
    ok "$tool present"
  else
    warn "$tool not found (optional)"
  fi
done

echo
if [ "$MISSING" -eq 0 ]; then
  echo "All required dependencies appear to be present."
  echo "Next: ./scripts/build.sh"
  exit 0
else
  echo "Some required dependencies are missing. See messages above."
  echo "Tip: run ./scripts/install-deps-ubuntu.sh (Ubuntu/Debian) for hints/installation."
  exit 1
fi
