# rust-cxxqt-wgpu-exploration

A small exploration project that wires **Rust + CXX-Qt (Qt 6 / QML) + wgpu** together.

Current demo:

- A Qt/QML desktop window (via `cxx-qt`)
- A Rust-backed `QObject` (`WgpuBridge`) exposed to QML
- A headless `wgpu` renderer that draws a **colored triangle on a dark scene** to a PNG, then displays it in the QML UI
- A standalone headless `wgpu` probe binary (no Qt) to verify GPU/device setup

> Note: the triangle is rendered offscreen with `wgpu` and shown in QML as an image (`target/wgpu-triangle.png`). This is a practical starting point before embedding a live wgpu surface into Qt.

## What it looks like (runtime flow)

```text
QML Button ("Render Triangle")
    -> WgpuBridge.render_triangle()  (Rust, exposed to QML as render_triangle)
    -> wgpu offscreen render (dark background + RGB triangle)
    -> target/wgpu-triangle.png
    -> QML Image reloads file URL (bridge.image_url)
```

## Project layout

```text
.
├── build.rs                  # CXX-Qt build: Qt modules + QML module registration
├── Cargo.toml
├── qml/
│   └── main.qml              # Dark UI, render/probe buttons, image display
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
    ├── triangle.rs           # wgpu offscreen triangle renderer -> PNG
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

### Linux packages (examples)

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

Check host dependencies:

```bash
./scripts/check-requirements.sh
```

More detailed hints:

```bash
./scripts/doctor.sh
```

If Qt is installed in a nonstandard location, source the env helper (it also sets `QT_QPA_PLATFORM` safely for Wayland/X11 sessions):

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

The app auto-renders a triangle on startup. You can also click:

- **Render Triangle**: renders a fresh frame with `wgpu` and reloads it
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
        type WgpuBridge = super::WgpuBridgeRust;

        #[qinvokable]
        fn run_probe(self: Pin<&mut WgpuBridge>);

        #[qinvokable]
        fn render_triangle(self: Pin<&mut WgpuBridge>);
    }
}
```

QML imports the generated module and calls into Rust:

```qml
import com.example.wgpu 1.0

WgpuBridge {
    id: bridge
}

Button {
    text: "Render Triangle"
    onClicked: bridge.render_triangle()
}
```

## wgpu triangle demo (current implementation)

The demo renders offscreen to an `Rgba8UnormSrgb` texture, copies pixels to a readback buffer, and saves a PNG.

Key pieces (simplified):

```wgsl
@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VsOut {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>( 0.0,  0.72),
        vec2<f32>(-0.62, -0.58),
        vec2<f32>( 0.62, -0.58)
    );
    // ...
}
```

```rust
let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
        ops: wgpu::Operations {
            load: wgpu::LoadOp::Clear(wgpu::Color { r: 0.02, g: 0.02, b: 0.04, a: 1.0 }),
            store: wgpu::StoreOp::Store,
        },
        ..
    })],
    ..
});
pass.set_pipeline(&pipeline);
pass.draw(0..3, 0..1);
```

Output file (used by QML):

```bash
ls -lh target/wgpu-triangle.png
```

## Scripts overview

```bash
./scripts/check-requirements.sh   # dependency check
./scripts/doctor.sh               # check + hints
./scripts/install-deps-ubuntu.sh  # Ubuntu/Debian helper (dry-run unless --apply)
./scripts/install-deps-fedora.sh  # Fedora/RHEL/Alma helper (dry-run unless --apply)
./scripts/build.sh                # build Qt UI (default) or --no-qt
./scripts/run.sh                  # run Qt UI (default) or --probe
source ./scripts/env.sh           # export Qt env vars for the current shell
```

## Troubleshooting

- **`Could not find Qt installation: QtMissing`**
  - Install Qt 6 dev packages and ensure `qmake6` is on `PATH`.
  - Or run: `source ./scripts/env.sh` after installing Qt.

- **Build fails with missing generated `cxx-qt-lib` `.cpp` files**
  - This can happen after an interrupted/contended build. Clean the affected build artifacts and retry:

```bash
rm -rf target/debug/build/cxx-qt-lib-*
source ./scripts/env.sh
cargo build -j 2
```

- **`Blocking waiting for file lock on build directory`**
  - Another `cargo` process is using the same `target/`.
  - Check and stop the stuck one (or wait):

```bash
pgrep -af 'cargo|rustc'
# then stop the specific PID(s) if needed
```

- **No suitable GPU adapter found (wgpu)**
  - Verify Vulkan/driver installation (Linux: `vulkaninfo`, `glxinfo`).

- **Window shows but no triangle image**
  - Check the status label in the app (it shows render errors/path).
  - Confirm the output file exists:

```bash
ls -l target/wgpu-triangle.png
```

## Next steps (good follow-ups)

- Replace PNG handoff with a real-time wgpu surface embedded in Qt/QML
- Move rendering to a dedicated thread and publish frames safely to UI
- Add resize/animation/time uniforms for a live triangle demo
- Add CI checks for `--no-qt` probe build and formatting
