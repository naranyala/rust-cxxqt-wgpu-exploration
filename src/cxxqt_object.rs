use std::path::PathBuf;
use std::pin::Pin;

#[cxx_qt::bridge]
mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    unsafe extern "RustQt" {
        // The QObject that will be exposed to QML as `WgpuBridge`
        #[qobject]
        #[qml_element]
        #[qproperty(QString, status)]
        #[qproperty(QString, image_url)]
        type WgpuBridge = super::WgpuBridgeRust;

        /// Invokable from QML as `runProbe()`
        #[qinvokable]
        fn run_probe(self: Pin<&mut WgpuBridge>);

        /// Invokable from QML as `renderTriangle()`
        #[qinvokable]
        fn render_triangle(self: Pin<&mut WgpuBridge>);
    }
}

use cxx_qt_lib::QString;

/// Rust-side state for the QObject
pub struct WgpuBridgeRust {
    status: QString,
    image_url: QString,
}

impl Default for WgpuBridgeRust {
    fn default() -> Self {
        Self {
            status: QString::from("Ready - render a wgpu triangle on a dark scene"),
            image_url: QString::from(""),
        }
    }
}

impl qobject::WgpuBridge {
    /// Runs a small headless wgpu probe and updates the status property.
    pub fn run_probe(mut self: Pin<&mut Self>) {
        let result = crate::wgpu_probe::probe();
        let msg = match result {
            Ok(info) => format!("wgpu OK: {info}"),
            Err(err) => format!("wgpu ERROR: {err}"),
        };
        self.as_mut().set_status(QString::from(&msg));
    }

    /// Renders a triangle with wgpu to a PNG and exposes it to QML as an image URL.
    pub fn render_triangle(mut self: Pin<&mut Self>) {
        let out_path = default_output_path();
        match crate::triangle::render_triangle_png(&out_path, 960, 540) {
            Ok(info) => {
                let url = path_to_file_url(&out_path);
                // Cache-bust so QML reloads the updated PNG.
                let nonce = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_millis())
                    .unwrap_or(0);
                let url_with_nonce = format!("{url}?t={nonce}");
                self.as_mut().set_image_url(QString::from(&url_with_nonce));
                self.as_mut().set_status(QString::from(&info));
            }
            Err(err) => {
                self.as_mut().set_status(QString::from(&format!("wgpu render ERROR: {err}")));
            }
        }
    }
}

fn default_output_path() -> PathBuf {
    // Prefer a stable location in the project when running from source.
    let mut p = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    p.push("target");
    p.push("wgpu-triangle.png");
    p
}

fn path_to_file_url(path: &PathBuf) -> String {
    // QML Image expects a URL. Use a simple file:// URL (works for local dev).
    let abs = if path.is_absolute() {
        path.clone()
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(path)
    };
    format!("file://{}", abs.display())
}
