#[cfg(feature = "qt-ui")]
fn find_qmake() -> Option<std::path::PathBuf> {
    use std::env;
    use std::path::PathBuf;
    use std::process::Command;

    // Explicit QMAKE override.
    if let Ok(qmake) = env::var("QMAKE") {
        let p = PathBuf::from(&qmake);
        if p.is_file() {
            return Some(p);
        }
    }

    // Local Qt kit (gitignored) or sibling projects' kits (common in this workspace).
    let manifest = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap_or_default());
    let mut roots = vec![manifest.join(".qt"), manifest.join("target/qt")];
    if let Some(parent) = manifest.parent() {
        // Reuse a Qt kit already downloaded for sibling CXX-Qt projects.
        for sibling in ["rust-cxxqt-clock-and-calendar", "rust-cxxqt-starter"] {
            roots.push(parent.join(sibling).join(".qt"));
            roots.push(parent.join(sibling).join("target/qt"));
        }
    }
    for root in roots {
        if let Ok(kits) = std::fs::read_dir(&root) {
            for kit in kits.flatten() {
                for rel in [
                    "msvc2022_64/bin/qmake.exe",
                    "msvc2019_64/bin/qmake.exe",
                    "gcc_64/bin/qmake",
                    "bin/qmake.exe",
                    "bin/qmake",
                    "bin/qmake6",
                ] {
                    let candidate = kit.path().join(rel);
                    if candidate.is_file() {
                        return Some(candidate);
                    }
                }
            }
        }
    }

    // Fall back to PATH lookup.
    let cmd = if cfg!(windows) { "where" } else { "which" };
    for candidate in ["qmake6", "qmake-qt6", "qmake", "qmake-qt5"] {
        if let Ok(out) = Command::new(cmd).arg(candidate).output() {
            if out.status.success() {
                let text = String::from_utf8_lossy(&out.stdout);
                if let Some(line) = text.lines().map(str::trim).find(|l| !l.is_empty()) {
                    return Some(PathBuf::from(line));
                }
            }
        }
    }
    None
}

fn main() {
    // Only run the CXX-Qt/QML build when the Qt UI feature is enabled.
    // This lets `cargo run --no-default-features --bin wgpu_probe` work on
    // machines without Qt installed (useful for validating the wgpu side).
    #[cfg(feature = "qt-ui")]
    {
        let qmake = find_qmake().unwrap_or_else(|| {
            panic!(
                "\n\nQt/qmake was not found.\nThe Qt/CXX-Qt + QML frontend needs Qt (Qt 6 recommended; Qt 5.15+ may work).\n\nFix options:\n  1) Install Qt (including Quick/QML) and ensure qmake is on PATH\n  2) Set QMAKE to the full qmake path, then rerun cargo\n  3) Place a Qt kit under ./.qt in this project (or reuse a sibling project's .qt kit)\n\nWindows PowerShell example:\n  $env:QMAKE='C:/Qt/6.8.0/msvc2022_64/bin/qmake.exe'\n  cargo run\n"
            )
        });

        // Pass the discovered qmake down to cxx-qt-build / qt-build-utils.
        std::env::set_var("QMAKE", &qmake);
        if let Some(bin_dir) = qmake.parent() {
            let existing = std::env::var_os("PATH").unwrap_or_default();
            let mut paths = std::env::split_paths(&existing).collect::<Vec<_>>();
            if !paths.iter().any(|p| p == bin_dir) {
                paths.insert(0, bin_dir.to_path_buf());
            }
            if let Ok(new_path) = std::env::join_paths(paths) {
                std::env::set_var("PATH", new_path);
            }
        }

        println!("cargo:rerun-if-changed=.qt");
        println!("cargo:rerun-if-env-changed=QMAKE");
        println!("cargo:rerun-if-env-changed=QT_VERSION_MAJOR");
        build_qt(&qmake);
    }

    #[cfg(not(feature = "qt-ui"))]
    {
        println!("cargo:warning=Building without 'qt-ui' feature; Qt/QML app is disabled. Use default features to enable.");
    }
}

#[cfg(feature = "qt-ui")]
fn build_qt(_qmake: &std::path::Path) {
    use cxx_qt_build::{CxxQtBuilder, QmlModule};

    // Rerun if QML changes
    println!("cargo:rerun-if-changed=qml/main.qml");
    println!("cargo:rerun-if-changed=src/cxxqt_object.rs");

    CxxQtBuilder::new()
        // Link Qt modules needed for QQmlApplicationEngine / QML
        .qt_module("Quick")
        .qt_module("Qml")
        .qt_module("Gui")
        // Register our Rust QObject bridge as a QML module
        .qml_module(QmlModule {
            uri: "com.example.wgpu",
            rust_files: &["src/cxxqt_object.rs"],
            qml_files: &["qml/main.qml"],
            ..Default::default()
        })
        .build();
}
