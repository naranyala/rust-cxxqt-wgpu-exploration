fn main() {
    // Only run the CXX-Qt/QML build when the Qt UI feature is enabled.
    // This lets `cargo run --no-default-features --bin wgpu_probe` work on
    // machines without Qt installed (useful for validating the wgpu side).
    #[cfg(feature = "qt-ui")]
    build_qt();

    #[cfg(not(feature = "qt-ui"))]
    {
        println!("cargo:warning=Building without 'qt-ui' feature; Qt/QML app is disabled. Use default features to enable.");
    }
}

#[cfg(feature = "qt-ui")]
fn build_qt() {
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
