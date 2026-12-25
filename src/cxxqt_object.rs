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
        #[qproperty(QString, demo_id)]
        type WgpuBridge = super::WgpuBridgeRust;

        /// Invokable from QML as `run_probe()`
        #[qinvokable]
        fn run_probe(self: Pin<&mut WgpuBridge>);

        /// Invokable from QML as `render_demo(demoId)`
        #[qinvokable]
        fn render_demo(self: Pin<&mut WgpuBridge>, demo_id: &QString);

        /// Invokable from QML as `render_current()`
        #[qinvokable]
        fn render_current(self: Pin<&mut WgpuBridge>);
    }
}

use cxx_qt_lib::QString;

/// Rust-side state for the QObject
pub struct WgpuBridgeRust {
    status: QString,
    image_url: QString,
    demo_id: QString,
}

impl Default for WgpuBridgeRust {
    fn default() -> Self {
        Self {
            status: QString::from("Ready - pick a demo and render"),
            image_url: QString::from(""),
            demo_id: QString::from(crate::demos::default_demo_id()),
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

    /// Render a specific demo by id.
    pub fn render_demo(mut self: Pin<&mut Self>, demo_id: &QString) {
        let demo = demo_id.to_string();
        let demo = if demo.trim().is_empty() {
            crate::demos::default_demo_id().to_string()
        } else {
            demo
        };

        self.as_mut().set_demo_id(QString::from(&demo));
        self.as_mut()
            .set_status(QString::from(&format!("Rendering '{demo}'...")));

        let out_path = default_output_path(&demo);
        match crate::demos::render_png(&demo, &out_path, 960, 540) {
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
                self.as_mut()
                    .set_status(QString::from(&format!("wgpu render ERROR: {err}")));
            }
        }
    }

    /// Render the currently selected demo.
    pub fn render_current(mut self: Pin<&mut Self>) {
        let current = self.as_ref().demo_id().to_string();
        let q = QString::from(&current);
        self.as_mut().render_demo(&q);
    }
}

fn default_output_path(demo_id: &str) -> PathBuf {
    // Prefer a stable location in the project when running from source.
    let mut p = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    p.push("target");
    p.push(format!("wgpu-demo-{demo_id}.png"));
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
