# Source this file to help cxx-qt-build and runtime locate Qt.
# Usage: source ./scripts/env.sh

# Prefer explicit QMAKE, then local .qt kit, then system qmake.
if [ -z "${QMAKE:-}" ]; then
  # Local project Qt kit (optional, gitignored)
  for candidate in "$PWD"/.qt/*/gcc_64/bin/qmake "$PWD"/.qt/*/bin/qmake; do
    if [ -x "$candidate" ]; then
      export QMAKE="$candidate"
      break
    fi
  done
fi

if [ -z "${QMAKE:-}" ]; then
  if command -v qmake6 >/dev/null 2>&1; then
    export QMAKE="$(command -v qmake6)"
  elif command -v qmake-qt6 >/dev/null 2>&1; then
    export QMAKE="$(command -v qmake-qt6)"
  elif command -v qmake >/dev/null 2>&1; then
    export QMAKE="$(command -v qmake)"
  fi
fi

if [ -z "${QMAKE:-}" ]; then
  echo "qmake not found. Install Qt dev packages, place a Qt kit under ./.qt, or set QMAKE manually." >&2
  return 1 2>/dev/null || exit 1
fi

export QMAKE
QT_BIN_DIR="$($QMAKE -query QT_INSTALL_BINS 2>/dev/null || true)"
QT_LIB_DIR="$($QMAKE -query QT_INSTALL_LIBS 2>/dev/null || true)"
QT_PLUGIN_DIR="$($QMAKE -query QT_INSTALL_PLUGINS 2>/dev/null || true)"
QT_QML_DIR="$($QMAKE -query QT_INSTALL_QML 2>/dev/null || true)"

if [ -n "$QT_BIN_DIR" ]; then export PATH="$QT_BIN_DIR:$PATH"; fi
if [ -n "$QT_LIB_DIR" ]; then
  # Prefer system lib dirs for non-Qt libs to avoid incompatible copies.
  _sys_lib_dirs="/lib64:/usr/lib64"
  export LD_LIBRARY_PATH="$QT_LIB_DIR:$_sys_lib_dirs${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
fi
if [ -n "$QT_PLUGIN_DIR" ]; then export QT_PLUGIN_PATH="$QT_PLUGIN_DIR${QT_PLUGIN_PATH:+:$QT_PLUGIN_PATH}"; fi
if [ -n "$QT_QML_DIR" ]; then export QML_IMPORT_PATH="$QT_QML_DIR${QML_IMPORT_PATH:+:$QML_IMPORT_PATH}"; fi

# Detect Qt major version for cxx-qt-build when not explicitly set.
if [ -z "${QT_VERSION_MAJOR:-}" ]; then
  QT_VERSION="$($QMAKE -query QT_VERSION 2>/dev/null || true)"
  case "$QT_VERSION" in
    5.*) export QT_VERSION_MAJOR=5 ;;
    6.*) export QT_VERSION_MAJOR=6 ;;
  esac
fi

# Pick a compatible QPA platform plugin when the session default is unavailable.
if [ -z "${QT_QPA_PLATFORM:-}" ] && [ -n "$QT_PLUGIN_DIR" ] && [ -d "$QT_PLUGIN_DIR/platforms" ]; then
  preferred=""
  case "$(uname -s 2>/dev/null || echo unknown)" in
    Linux)
      if [ "${XDG_SESSION_TYPE:-}" = "wayland" ] || [ -n "${WAYLAND_DISPLAY:-}" ]; then
        preferred="wayland xcb offscreen"
      elif [ -n "${DISPLAY:-}" ]; then
        preferred="xcb wayland offscreen"
      else
        preferred="offscreen"
      fi
      ;;
    Darwin) preferred="cocoa" ;;
    *) preferred="offscreen" ;;
  esac
  for platform in $preferred; do
    if ls "$QT_PLUGIN_DIR/platforms/"*"${platform}"* >/dev/null 2>&1; then
      export QT_QPA_PLATFORM="$platform"
      break
    fi
  done
fi

echo "QMAKE=$QMAKE"
echo "QT_VERSION=$($QMAKE -query QT_VERSION 2>/dev/null || echo unknown)"
[ -n "${QT_VERSION_MAJOR:-}" ] && echo "QT_VERSION_MAJOR=$QT_VERSION_MAJOR"
[ -n "${QT_QPA_PLATFORM:-}" ] && echo "QT_QPA_PLATFORM=$QT_QPA_PLATFORM"
