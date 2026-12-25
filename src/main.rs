#[cfg(feature = "qt-ui")]
mod cxxqt_object;
mod triangle;
mod wgpu_probe;

#[cfg(feature = "qt-ui")]
use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QUrl};

#[cfg(feature = "qt-ui")]
fn main() {
    // Basic logging (use RUST_LOG=info to see more)
    env_logger::init();

    // Create the Qt application
    let mut app = QGuiApplication::new();

    // Create a QML engine
    let mut engine = QQmlApplicationEngine::new();

    // Load the QML file from the source tree (run from project root).
    // cxx-qt-build also packages QML as a QRC resource; if you prefer the
    // packaged path, use:
    //   engine.load(&QUrl::from("qrc:/qt/qml/com/example/wgpu/qml/main.qml"));
    if let Some(engine) = engine.as_mut() {
        engine.load(&QUrl::from("qml/main.qml"));
    }

    // Run the Qt event loop
    if let Some(app) = app.as_mut() {
        app.exec();
    }
}

#[cfg(not(feature = "qt-ui"))]
fn main() {
    eprintln!("This binary was built without the 'qt-ui' feature.");
    eprintln!("Build with default features to run the QML UI:");
    eprintln!("  cargo run");
    eprintln!("Or run the headless probe instead:");
    eprintln!("  cargo run --no-default-features --bin wgpu_probe");
    std::process::exit(2);
}
