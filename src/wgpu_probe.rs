use std::fmt::Write as _;

/// Performs a minimal wgpu initialization to confirm the stack works.
/// This is intentionally headless (no surface) so it can run in CI or
/// on machines without a visible window during early exploration.
pub fn probe() -> Result<String, String> {
    // wgpu uses async APIs; pollster gives us a tiny blocking executor.
    pollster::block_on(probe_async())
}

async fn probe_async() -> Result<String, String> {
    let instance = wgpu::Instance::default();

    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            compatible_surface: None,
            force_fallback_adapter: false,
        })
        .await
        .ok_or_else(|| "No suitable GPU adapter found".to_string())?;

    let info = adapter.get_info();

    let (device, _queue) = adapter
        .request_device(
            &wgpu::DeviceDescriptor {
                label: Some("cxxqt-wgpu-probe-device"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::downlevel_defaults(),
            },
            None,
        )
        .await
        .map_err(|e| format!("Failed to create device: {e}"))?;

    // Touch the device so it's not optimized away in trivial builds.
    let _ = device.features();

    let mut out = String::new();
    let _ = write!(
        &mut out,
        "{} ({:?}, {:?})",
        info.name, info.backend, info.device_type
    );

    Ok(out)
}
