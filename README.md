# rust-cxxqt-wgpu-exploration

A small exploration project that wires **Rust + CXX-Qt (Qt 6 / QML) + wgpu** together.

Current demo:

- A Qt/QML desktop window (via `cxx-qt`) with a **left sidebar demo picker**
- A Rust-backed `QObject` (`WgpuBridge`) exposed to QML
- Headless `wgpu` renderers that draw demo frames to PNG files, then display them in the QML UI (dark scene)
- A standalone headless `wgpu` probe binary (no Qt) to verify GPU/device setup

> Note: demos are rendered offscreen with `wgpu` and shown in QML as an image (`target/wgpu-demo-<id>.png`). This is a practical starting point before embedding a live wgpu surface into Qt.

## Available wgpu demos

- `triangle` - RGB triangle on dark background
- `neon_circle` - SDF neon ring glow (fullscreen shader)
- `gradient` - dark gradient + subtle accent glow
- `checker` - dark checkerboard with vignette
- `mandelbrot` - Mandelbrot fractal (dark palette)
- `julia` - Julia set fractal (animated-looking color bands)
- `plasma` - cosine-palette plasma glow
- `metaballs` - soft SDF metaballs with neon blend
- `voronoi` - colored Voronoi cells with edge highlights
- `starfield` - layered procedural starfield with nebula tint
- `ripples` - interfering neon ripples
- `hex_grid` - glowing procedural hex grid

## Runtime flow

```text
QML sidebar click
    -> WgpuBridge.render_demo(demo_id)  (Rust, via CXX-Qt)
    -> wgpu offscreen render (dark background scene)
    -> target/wgpu-demo-<demo_id>.png
    -> QML Image reloads file URL (bridge.image_url)
```

## Project layout

```text
.
├── build.rs                  # CXX-Qt build: Qt modules + QML module registration
├── Cargo.toml
├── qml/
│   └── main.qml              # Left sidebar + dark render view + status
├── scripts/
│   ├── build.sh              # Build (Qt UI by default, or --no-qt probe only)
│   ├── check-requirements.sh # Host dependency check
│   ├── doctor.sh             # Checks + project-specific hints
│   ├── env.sh                # Sourceable Qt env detection (QMAKE/PATH/plugins/platform)
│   ├── install-deps-fedora.sh
│   ├── install-deps-ubuntu.sh
│   └── run.sh                # Run Qt UI or --probe
└── src/
    ├── main.rs               # Qt app bootstrap (QGuiApplication + QQmlApplicationEngine)
    ├── lib.rs
    ├── cxxqt_object.rs       # #[cxx_qt::bridge] QObject exposed to QML
    ├── demos.rs              # wgpu demo registry + offscreen renderers -> PNG
    ├── wgpu_probe.rs         # headless adapter/device probe
    └── bin/
        └── wgpu_probe.rs     # CLI probe binary
```

## Requirements

### Required (full Qt + wgpu app)

- Rust (stable) + Cargo (`rustup`)
- C/C++ toolchain (`gcc`/`g++` or `clang`)
- Qt 6 dev packages (QML/Quick) and `qmake6` discoverable
- A working `wgpu` backend (Vulkan/Metal/DX12/OpenGL depending on platform)

### Linux package helpers

Ubuntu/Debian (dry-run by default; add `--apply` to install):

```bash
./scripts/install-deps-ubuntu.sh
# or actually install:
./scripts/install-deps-ubuntu.sh --apply
```

Fedora / RHEL / AlmaLinux family:

```bash
./scripts/install-deps-fedora.sh
# or actually install:
./scripts/install-deps-fedora.sh --apply
```

Manual Fedora/AlmaLinux example (Qt 6):

```bash
sudo dnf install -y \
  gcc gcc-c++ make cmake pkgconf-pkg-config \
  qt6-qtbase-devel qt6-qtdeclarative-devel qt6-qtquickcontrols2-devel \
  vulkan-loader vulkan-tools mesa-vulkan-drivers mesa-libGL-devel
```

## Quick checks

```bash
./scripts/check-requirements.sh
./scripts/doctor.sh
```

If Qt is installed in a nonstandard location, source the env helper:

```bash
source ./scripts/env.sh
echo "$QMAKE"
```

## Build

Build the full CXX-Qt + QML app (default):

```bash
./scripts/build.sh
```

Release build:

```bash
./scripts/build.sh --release
```

Build only the headless wgpu probe (no Qt required):

```bash
./scripts/build.sh --no-qt
```

Equivalent raw Cargo commands:

```bash
# Full Qt UI
cargo build

# Headless probe only (no Qt/CXX-Qt build)
cargo run --no-default-features --bin wgpu_probe
```

## Run

Run the Qt/QML app:

```bash
./scripts/run.sh
```

The app auto-renders the default demo on startup. Use the left sidebar to pick a demo, or:

- **Render Selected**: renders the selected demo with `wgpu` and reloads it
- **Probe GPU**: prints adapter/backend info in the status line

Run the headless probe (no Qt window):

```bash
./scripts/run.sh --probe
# or
cargo run --no-default-features --bin wgpu_probe
```

Example probe output:

```text
wgpu probe OK: Intel(R) HD Graphics 620 (KBL GT2F) (Vulkan, IntegratedGpu)
```

## CXX-Qt integration (how it's wired)

`build.rs` registers a QML module and links Qt modules:

```rust
CxxQtBuilder::new()
    .qt_module("Quick")
    .qt_module("Qml")
    .qt_module("Gui")
    .qml_module(QmlModule {
        uri: "com.example.wgpu",
        rust_files: &["src/cxxqt_object.rs"],
        qml_files: &["qml/main.qml"],
        ..Default::default()
    })
    .build();
```

`src/cxxqt_object.rs` exposes a Rust QObject to QML:

```rust
#[cxx_qt::bridge]
mod qobject {
    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QString, status)]
        #[qproperty(QString, image_url)]
        #[qproperty(QString, demo_id)]
        type WgpuBridge = super::WgpuBridgeRust;

        #[qinvokable]
        fn run_probe(self: Pin<&mut WgpuBridge>);

        #[qinvokable]
        fn render_demo(self: Pin<&mut WgpuBridge>, demo_id: &QString);

        #[qinvokable]
        fn render_current(self: Pin<&mut WgpuBridge>);
    }
}
```

QML imports the generated module and calls into Rust (note CXX-Qt exposes snake_case names as-is):

```qml
import com.example.wgpu 1.0

WgpuBridge { id: bridge }

Button {
    text: "Render Selected"
    onClicked: bridge.render_demo("triangle")
}
```

## Adding a new wgpu demo

1. Add a new shader constant in `src/demos.rs`
2. Add a `DemoDef { id, label }` entry in `DEMOS`
3. Map the id in `shader_for()`
4. Add a matching `ListElement` in `qml/main.qml` (or later switch to a model driven from Rust)

Minimal pattern:

```rust
pub const DEMOS: &[DemoDef] = &[
    DemoDef { id: "triangle", label: "RGB Triangle" },
    DemoDef { id: "my_demo",  label: "My Demo" },
];

fn shader_for(demo: &str) -> Option<&'static str> {
    match demo {
        "triangle" => Some(TRIANGLE_WGSL),
        "my_demo" => Some(MY_DEMO_WGSL),
        _ => None,
    }
}
```

## Troubleshooting

- **`Could not find Qt installation: QtMissing`**
  - Install Qt 6 dev packages and ensure `qmake6` is on `PATH`.
  - Or run: `source ./scripts/env.sh` after installing Qt.

- **QML `TypeError: Property 'render_demo' ... is not a function`**
  - Rebuild after Rust bridge changes (`cargo build` / `bash scripts/run.sh`).
  - CXX-Qt exposes Rust names directly in this setup (use `render_demo`, `render_current`, `image_url`, `demo_id`).

- **Build fails with missing generated `cxx-qt-lib` `.cpp` files**
  - This can happen after an interrupted/contended build. Clean the affected build artifacts and retry:

```bash
rm -rf target/debug/build/cxx-qt-lib-*
source ./scripts/env.sh
cargo build -j 2
```

- **`Blocking waiting for file lock on build directory`**
  - Another `cargo` process is using the same `target/`.

```bash
pgrep -af 'cargo|rustc'
# stop the specific PID(s) if needed
```

- **No suitable GPU adapter found (wgpu)**
  - Verify Vulkan/driver installation (Linux: `vulkaninfo`, `glxinfo`).

- **Window shows but no image**
  - Check the status label in the app (it shows render errors/path).
  - Confirm the output file exists:

```bash
ls -l target/wgpu-demo-*.png
```

## Next steps (good follow-ups)

- Replace PNG handoff with a real-time wgpu surface embedded in Qt/QML
- Move rendering to a dedicated thread and publish frames safely to UI
- Add animation/time uniforms (spinning triangle, animated SDF, etc.)
- Expose demo list from Rust to QML (single source of truth)
- Add CI checks for `--no-qt` probe build and formatting
