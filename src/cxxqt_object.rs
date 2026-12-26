use std::path::PathBuf;
use std::pin::Pin;
use std::sync::{Mutex, OnceLock};

#[derive(Default)]
struct RenderJobState {
    running: bool,
    /// (demo_id, image_url, status) when a finished result is waiting to be picked up.
    finished: Option<(String, String, String)>,
}

static RENDER_JOB: OnceLock<Mutex<RenderJobState>> = OnceLock::new();

fn render_job() -> &'static Mutex<RenderJobState> {
    RENDER_JOB.get_or_init(|| Mutex::new(RenderJobState::default()))
}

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
        #[qproperty(bool, busy)]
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

        /// Poll for completed background render job (called by QML Timer).
        #[qinvokable]
        fn poll_render(self: Pin<&mut WgpuBridge>);
    }
}

use cxx_qt_lib::QString;

/// Rust-side state for the QObject
pub struct WgpuBridgeRust {
    status: QString,
    image_url: QString,
    demo_id: QString,
    busy: bool,
}

impl Default for WgpuBridgeRust {
    fn default() -> Self {
        // Kick off GPU/adapter/device/pipeline warmup in background so first click is fast.
        std::thread::spawn(|| {
            let _ = crate::demos::warm_up();
        });
        Self {
            status: QString::from("Ready - pick a demo and render"),
            image_url: QString::from(""),
            demo_id: QString::from(crate::demos::default_demo_id()),
            busy: false,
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

    /// Render a specific demo by id (non-blocking: runs on a background thread).
    pub fn render_demo(mut self: Pin<&mut Self>, demo_id: &QString) {
        let demo = demo_id.to_string();
        let demo = if demo.trim().is_empty() {
            crate::demos::default_demo_id().to_string()
        } else {
            demo
        };

        self.as_mut().set_demo_id(QString::from(&demo));

        // If a render is already running, coalesce by just recording the latest request
        // as the status (the running job will finish; user can click again). Simple guard.
        {
            let mut job = match render_job().lock() {
                Ok(g) => g,
                Err(_) => {
                    self.as_mut()
                        .set_status(QString::from("wgpu render ERROR: job mutex poisoned"));
                    return;
                }
            };
            if job.running {
                self.as_mut().set_status(QString::from(&format!(
                    "Rendering '{demo}'... (queued after current)"
                )));
                // Store desired demo; we launch a follow-up by letting QML trigger again,
                // but to keep it simple we mark the finished slot as a pending request.
                // Easiest: drop and let the next poll trigger another render via busy flag.
                // We'll just remember the requested demo in status; the UI also re-requests on click.
                // Instead, set a pending marker:
                job.finished = Some((demo.clone(), String::new(), format!("__PENDING__:{demo}")));
                self.as_mut().set_busy(true);
                return;
            }
            job.running = true;
            job.finished = None;
        }

        self.as_mut().set_busy(true);
        self.as_mut()
            .set_status(QString::from(&format!("Rendering '{demo}'...")));

        let out_path = default_output_path(&demo);
        std::thread::spawn(move || {
            let result = crate::demos::render_png_cached(&demo, &out_path, 960, 540);
            let (image_url, status) = match result {
                Ok(info) => {
                    let url = path_to_file_url(&out_path);
                    let nonce = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_millis())
                        .unwrap_or(0);
                    (format!("{url}?t={nonce}"), info)
                }
                Err(err) => (String::new(), format!("wgpu render ERROR: {err}")),
            };
            if let Ok(mut job) = render_job().lock() {
                // Preserve a pending request (if any) that arrived while running.
                let pending = job.finished.take().and_then(|(d, u, s)| {
                    if s.starts_with("__PENDING__:") {
                        Some(d)
                    } else {
                        // shouldn't happen; keep as finished
                        job.finished = Some((d, u, s));
                        None
                    }
                });
                job.running = false;
                if let Some(pending_demo) = pending {
                    // Store as a special pending marker for poll_render to pick up.
                    job.finished = Some((pending_demo, String::new(), "__PENDING__".to_string()));
                } else {
                    job.finished = Some((demo, image_url, status));
                }
            }
        });
    }

    /// Poll for completed background render job (called by QML Timer).
    pub fn poll_render(mut self: Pin<&mut Self>) {
        let finished = {
            let mut job = match render_job().lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            job.finished.take()
        };

        if let Some((demo, image_url, status)) = finished {
            if status == "__PENDING__" {
                // A newer demo was requested while rendering; start it now.
                let q = QString::from(&demo);
                self.as_mut().render_demo(&q);
                return;
            }
            if !image_url.is_empty() {
                self.as_mut().set_image_url(QString::from(&image_url));
            }
            self.as_mut().set_status(QString::from(&status));
            self.as_mut().set_busy(false);
        } else {
            // No finished result; if not running, ensure busy is false.
            let running = render_job().lock().map(|j| j.running).unwrap_or(false);
            if !running && *self.as_ref().busy() {
                self.as_mut().set_busy(false);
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
