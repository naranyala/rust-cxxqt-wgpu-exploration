use image::{ImageBuffer, Rgba};
use std::path::PathBuf;

#[derive(Clone, Copy)]
pub struct DemoDef {
    pub id: &'static str,
    pub label: &'static str,
}

pub const DEMOS: &[DemoDef] = &[
    DemoDef { id: "triangle", label: "RGB Triangle" },
    DemoDef { id: "neon_circle", label: "Neon Circle (SDF)" },
    DemoDef { id: "gradient", label: "Dark Gradient Quad" },
    DemoDef { id: "checker", label: "Checkerboard" },
    DemoDef { id: "mandelbrot", label: "Mandelbrot" },
];

pub fn default_demo_id() -> &'static str {
    DEMOS[0].id
}

pub fn render_png(demo: &str, output: &PathBuf, width: u32, height: u32) -> Result<String, String> {
    let shader = shader_for(demo).ok_or_else(|| format!("Unknown demo: {demo}"))?;
    let label = DEMOS.iter().find(|d| d.id == demo).map(|d| d.label).unwrap_or(demo);
    pollster::block_on(render_shader_png(demo, label, shader, output, width, height))
}

fn shader_for(demo: &str) -> Option<&'static str> {
    match demo {
        "triangle" => Some(TRIANGLE_WGSL),
        "neon_circle" => Some(NEON_CIRCLE_WGSL),
        "gradient" => Some(GRADIENT_WGSL),
        "checker" => Some(CHECKER_WGSL),
        "mandelbrot" => Some(MANDELBROT_WGSL),
        _ => None,
    }
}

async fn render_shader_png(
    demo_id: &str,
    label: &str,
    shader_src: &str,
    output: &PathBuf,
    width: u32,
    height: u32,
) -> Result<String, String> {
    let instance = wgpu::Instance::default();
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            compatible_surface: None,
            force_fallback_adapter: false,
        })
        .await
        .ok_or_else(|| "No suitable GPU adapter found".to_string())?;

    let (device, queue) = adapter
        .request_device(
            &wgpu::DeviceDescriptor {
                label: Some("demo-device"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::downlevel_defaults(),
            },
            None,
        )
        .await
        .map_err(|e| format!("Failed to create device: {e}"))?;

    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("demo-render-target"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());

    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("demo-shader"),
        source: wgpu::ShaderSource::Wgsl(shader_src.into()),
    });

    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("demo-pipeline-layout"),
        bind_group_layouts: &[],
        push_constant_ranges: &[],
    });

    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("demo-pipeline"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: "vs_main",
            buffers: &[],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: "fs_main",
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::REPLACE),
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            ..Default::default()
        },
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview: None,
    });

    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("demo-encoder"),
    });

    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("demo-pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                resolve_target: None,
                ops: wgpu::Operations {
                    // Dark scene background
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: 0.02,
                        g: 0.02,
                        b: 0.04,
                        a: 1.0,
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        pass.set_pipeline(&pipeline);
        // Fullscreen/triangle demos all draw 3 vertices (triangle list).
        // The fullscreen shaders use a full-screen triangle trick.
        pass.draw(0..3, 0..1);
    }

    // Copy texture to a CPU-readable buffer.
    let bytes_per_pixel = 4u32;
    let unpadded_bytes_per_row = width * bytes_per_pixel;
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT; // 256
    let padded_bytes_per_row = ((unpadded_bytes_per_row + align - 1) / align) * align;
    let buffer_size = (padded_bytes_per_row * height) as u64;

    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("demo-readback"),
        size: buffer_size,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    encoder.copy_texture_to_buffer(
        wgpu::ImageCopyTexture {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::ImageCopyBuffer {
            buffer: &readback,
            layout: wgpu::ImageDataLayout {
                offset: 0,
                bytes_per_row: Some(padded_bytes_per_row),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );

    queue.submit(Some(encoder.finish()));

    let slice = readback.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |res| {
        let _ = tx.send(res);
    });
    device.poll(wgpu::Maintain::Wait);
    rx.recv()
        .map_err(|_| "Failed to receive map result".to_string())?
        .map_err(|e| format!("Failed to map readback buffer: {e}"))?;

    let data = slice.get_mapped_range();
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for row in 0..height as usize {
        let start = row * padded_bytes_per_row as usize;
        let end = start + unpadded_bytes_per_row as usize;
        pixels.extend_from_slice(&data[start..end]);
    }
    drop(data);
    readback.unmap();

    let img: ImageBuffer<Rgba<u8>, _> = ImageBuffer::from_raw(width, height, pixels)
        .ok_or_else(|| "Image buffer creation failed".to_string())?;

    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("Failed to create output dir: {e}"))?;
    }
    img.save(output)
        .map_err(|e| format!("Failed to save PNG {}: {e}", output.display()))?;

    Ok(format!(
        "Rendered '{label}' ({demo_id}) {}x{} -> {}",
        width,
        height,
        output.display()
    ))
}

// --- Shaders ---
// All demos draw 3 vertices (TriangleList). Demos that want a full-screen
// effect use the "fullscreen triangle" trick.

const TRIANGLE_WGSL: &str = r#"
struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) color: vec3<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VsOut {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>( 0.0,  0.72),
        vec2<f32>(-0.62, -0.58),
        vec2<f32>( 0.62, -0.58)
    );
    var colors = array<vec3<f32>, 3>(
        vec3<f32>(1.0, 0.35, 0.35),
        vec3<f32>(0.35, 1.0, 0.55),
        vec3<f32>(0.35, 0.6, 1.0)
    );
    var out: VsOut;
    out.pos = vec4<f32>(positions[vid], 0.0, 1.0);
    out.color = colors[vid];
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(in.color, 1.0);
}
"#;

const NEON_CIRCLE_WGSL: &str = r#"
struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VsOut {
    // Fullscreen triangle
    var pos = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -3.0),
        vec2<f32>( 3.0,  1.0),
        vec2<f32>(-1.0,  1.0)
    );
    var out: VsOut;
    let p = pos[vid];
    out.pos = vec4<f32>(p, 0.0, 1.0);
    // Map to [-1,1] with aspect-ish feel (we'll just use uv)
    out.uv = vec2<f32>(p.x, -p.y);
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let uv = in.uv;
    let d = length(uv) - 0.55;
    let ring = exp(-8.0 * abs(d));
    let glow = 0.015 / (abs(d) + 0.02);
    let bg = vec3<f32>(0.015, 0.015, 0.03);
    let neon = vec3<f32>(0.2, 0.9, 1.0) * (ring * 1.2 + glow * 0.35);
    let inner = smoothstep(0.0, -0.25, d) * vec3<f32>(0.02, 0.05, 0.08);
    let col = bg + neon + inner;
    return vec4<f32>(col, 1.0);
}
"#;

const GRADIENT_WGSL: &str = r#"
struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VsOut {
    var pos = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -3.0),
        vec2<f32>( 3.0,  1.0),
        vec2<f32>(-1.0,  1.0)
    );
    let p = pos[vid];
    var out: VsOut;
    out.pos = vec4<f32>(p, 0.0, 1.0);
    out.uv = p * 0.5 + vec2<f32>(0.5, 0.5);
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let uv = in.uv;
    let top = vec3<f32>(0.05, 0.08, 0.16);
    let bottom = vec3<f32>(0.01, 0.01, 0.02);
    var col = mix(bottom, top, clamp(1.0 - uv.y, 0.0, 1.0));
    // subtle accent glow
    let d = distance(uv, vec2<f32>(0.75, 0.35));
    col += vec3<f32>(0.25, 0.1, 0.35) * exp(-6.0 * d);
    return vec4<f32>(col, 1.0);
}
"#;

const CHECKER_WGSL: &str = r#"
struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VsOut {
    var pos = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -3.0),
        vec2<f32>( 3.0,  1.0),
        vec2<f32>(-1.0,  1.0)
    );
    let p = pos[vid];
    var out: VsOut;
    out.pos = vec4<f32>(p, 0.0, 1.0);
    out.uv = p;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let uv = in.uv * 4.0;
    let cx = floor(uv.x);
    let cy = floor(uv.y);
    let m = (i32(cx) + i32(cy)) & 1;
    let a = vec3<f32>(0.08, 0.09, 0.12);
    let b = vec3<f32>(0.02, 0.02, 0.03);
    var col = select(a, b, m == 0);
    // vignette
    let r = length(in.uv) * 0.6;
    col *= 1.0 - smoothstep(0.3, 1.1, r);
    return vec4<f32>(col, 1.0);
}
"#;

const MANDELBROT_WGSL: &str = r#"
struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VsOut {
    var pos = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -3.0),
        vec2<f32>( 3.0,  1.0),
        vec2<f32>(-1.0,  1.0)
    );
    let p = pos[vid];
    var out: VsOut;
    out.pos = vec4<f32>(p, 0.0, 1.0);
    out.uv = p;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    // Center/scale for a nice view
    let c = in.uv * vec2<f32>(1.4, 1.0) + vec2<f32>(-0.45, 0.0);
    var z = vec2<f32>(0.0, 0.0);
    var i: u32 = 0u;
    let max_iter: u32 = 120u;
    loop {
        if (i >= max_iter) { break; }
        let x = (z.x * z.x - z.y * z.y) + c.x;
        let y = (2.0 * z.x * z.y) + c.y;
        z = vec2<f32>(x, y);
        if (dot(z, z) > 4.0) { break; }
        i = i + 1u;
    }
    if (i == max_iter) {
        return vec4<f32>(0.01, 0.01, 0.02, 1.0);
    }
    let t = f32(i) / f32(max_iter);
    // Dark-friendly palette
    let col = 0.5 + 0.5 * cos(6.28318 * (vec3<f32>(0.0, 0.33, 0.67) + t * 1.5 + vec3<f32>(0.2, 0.1, 0.0)));
    return vec4<f32>(col * (0.25 + 0.75 * t), 1.0);
}
"#;
