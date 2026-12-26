use image::{ImageBuffer, Rgba};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Copy)]
pub struct DemoDef {
    pub id: &'static str,
    pub label: &'static str,
}

pub const DEMOS: &[DemoDef] = &[
    DemoDef {
        id: "triangle",
        label: "RGB Triangle",
    },
    DemoDef {
        id: "neon_circle",
        label: "Neon Circle (SDF)",
    },
    DemoDef {
        id: "gradient",
        label: "Dark Gradient Quad",
    },
    DemoDef {
        id: "checker",
        label: "Checkerboard",
    },
    DemoDef {
        id: "mandelbrot",
        label: "Mandelbrot",
    },
    DemoDef {
        id: "julia",
        label: "Julia Fractal",
    },
    DemoDef {
        id: "plasma",
        label: "Plasma Glow",
    },
    DemoDef {
        id: "metaballs",
        label: "Metaballs",
    },
    DemoDef {
        id: "voronoi",
        label: "Voronoi Cells",
    },
    DemoDef {
        id: "starfield",
        label: "Starfield",
    },
    DemoDef {
        id: "ripples",
        label: "Neon Ripples",
    },
    DemoDef {
        id: "hex_grid",
        label: "Hex Grid",
    },
];

pub fn default_demo_id() -> &'static str {
    DEMOS[0].id
}

pub fn demo_label(demo: &str) -> &str {
    DEMOS
        .iter()
        .find(|d| d.id == demo)
        .map(|d| d.label)
        .unwrap_or(demo)
}

fn shader_for(demo: &str) -> Option<&'static str> {
    match demo {
        "triangle" => Some(TRIANGLE_WGSL),
        "neon_circle" => Some(NEON_CIRCLE_WGSL),
        "gradient" => Some(GRADIENT_WGSL),
        "checker" => Some(CHECKER_WGSL),
        "mandelbrot" => Some(MANDELBROT_WGSL),
        "julia" => Some(JULIA_WGSL),
        "plasma" => Some(PLASMA_WGSL),
        "metaballs" => Some(METABALLS_WGSL),
        "voronoi" => Some(VORONOI_WGSL),
        "starfield" => Some(STARFIELD_WGSL),
        "ripples" => Some(RIPPLES_WGSL),
        "hex_grid" => Some(HEX_GRID_WGSL),
        _ => None,
    }
}

/// Backwards-compatible one-shot render used by CLI-style callers.
pub fn render_png(demo: &str, output: &PathBuf, width: u32, height: u32) -> Result<String, String> {
    let mut renderer = WgpuRenderer::new(width, height)?;
    renderer.render_png(demo, output)
}

/// Reusable renderer: keeps GPU device/queue, compiled pipelines, and readback buffers alive.
pub struct WgpuRenderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    format: wgpu::TextureFormat,
    width: u32,
    height: u32,
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    readback: wgpu::Buffer,
    padded_bytes_per_row: u32,
    unpadded_bytes_per_row: u32,
    pipelines: HashMap<String, wgpu::RenderPipeline>,
}

impl WgpuRenderer {
    pub fn new(width: u32, height: u32) -> Result<Self, String> {
        pollster::block_on(Self::new_async(width, height))
    }

    async fn new_async(width: u32, height: u32) -> Result<Self, String> {
        let instance = wgpu::Instance::default();
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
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
        let (texture, view, readback, padded_bytes_per_row, unpadded_bytes_per_row) =
            create_targets(&device, format, width, height);

        Ok(Self {
            device,
            queue,
            format,
            width,
            height,
            texture,
            view,
            readback,
            padded_bytes_per_row,
            unpadded_bytes_per_row,
            pipelines: HashMap::new(),
        })
    }

    fn ensure_size(&mut self, width: u32, height: u32) {
        if self.width == width && self.height == height {
            return;
        }
        let (texture, view, readback, padded_bytes_per_row, unpadded_bytes_per_row) =
            create_targets(&self.device, self.format, width, height);
        self.width = width;
        self.height = height;
        self.texture = texture;
        self.view = view;
        self.readback = readback;
        self.padded_bytes_per_row = padded_bytes_per_row;
        self.unpadded_bytes_per_row = unpadded_bytes_per_row;
    }

    fn ensure_pipeline(&mut self, demo: &str) -> Result<(), String> {
        if self.pipelines.contains_key(demo) {
            return Ok(());
        }
        let shader_src = shader_for(demo).ok_or_else(|| format!("Unknown demo: {demo}"))?;
        let shader = self
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("demo-shader"),
                source: wgpu::ShaderSource::Wgsl(shader_src.into()),
            });
        let pipeline_layout = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("demo-pipeline-layout"),
                bind_group_layouts: &[],
                push_constant_ranges: &[],
            });
        let pipeline = self
            .device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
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
                        format: self.format,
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
        self.pipelines.insert(demo.to_string(), pipeline);
        Ok(())
    }

    pub fn render_png(&mut self, demo: &str, output: &PathBuf) -> Result<String, String> {
        let label = demo_label(demo);
        let width = self.width;
        let height = self.height;

        // Ensure pipeline exists (mutable borrow), then borrow immutably for render.
        self.ensure_pipeline(demo)?;
        let pipeline = self
            .pipelines
            .get(demo)
            .ok_or_else(|| "pipeline missing".to_string())?;

        // Encode + submit render.
        {
            let mut encoder = self
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("demo-encoder"),
                });
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("demo-pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &self.view,
                        resolve_target: None,
                        ops: wgpu::Operations {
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
                pass.set_pipeline(pipeline);
                pass.draw(0..3, 0..1);
            }

            encoder.copy_texture_to_buffer(
                wgpu::ImageCopyTexture {
                    texture: &self.texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::ImageCopyBuffer {
                    buffer: &self.readback,
                    layout: wgpu::ImageDataLayout {
                        offset: 0,
                        bytes_per_row: Some(self.padded_bytes_per_row),
                        rows_per_image: Some(height),
                    },
                },
                wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
            );
            self.queue.submit(Some(encoder.finish()));
        }

        // Read back.
        let slice = self.readback.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |res| {
            let _ = tx.send(res);
        });
        self.device.poll(wgpu::Maintain::Wait);
        rx.recv()
            .map_err(|_| "Failed to receive map result".to_string())?
            .map_err(|e| format!("Failed to map readback buffer: {e}"))?;

        let data = slice.get_mapped_range();
        let mut pixels = Vec::with_capacity((width * height * 4) as usize);
        for row in 0..height as usize {
            let start = row * self.padded_bytes_per_row as usize;
            let end = start + self.unpadded_bytes_per_row as usize;
            pixels.extend_from_slice(&data[start..end]);
        }
        drop(data);
        self.readback.unmap();

        let img: ImageBuffer<Rgba<u8>, _> = ImageBuffer::from_raw(width, height, pixels)
            .ok_or_else(|| "Image buffer creation failed".to_string())?;
        if let Some(parent) = output.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create output dir: {e}"))?;
        }
        img.save(output)
            .map_err(|e| format!("Failed to save PNG {}: {e}", output.display()))?;

        Ok(format!(
            "Rendered '{label}' ({demo}) {}x{} -> {}",
            width,
            height,
            output.display()
        ))
    }
}

fn create_targets(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    width: u32,
    height: u32,
) -> (wgpu::Texture, wgpu::TextureView, wgpu::Buffer, u32, u32) {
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
    (
        texture,
        view,
        readback,
        padded_bytes_per_row,
        unpadded_bytes_per_row,
    )
}

// --- Global renderer used by the Qt UI (keeps GPU state warm between renders) ---

static RENDERER: OnceLock<Mutex<Result<WgpuRenderer, String>>> = OnceLock::new();

fn renderer() -> &'static Mutex<Result<WgpuRenderer, String>> {
    RENDERER.get_or_init(|| Mutex::new(WgpuRenderer::new(960, 540)))
}

/// Eagerly initialize the global renderer and precompile demo pipelines.
pub fn warm_up() -> Result<(), String> {
    let mut guard = renderer()
        .lock()
        .map_err(|_| "renderer mutex poisoned".to_string())?;
    let renderer = match guard.as_mut() {
        Ok(r) => r,
        Err(e) => return Err(e.clone()),
    };
    // Precompile all shaders/pipelines so first user click is instant.
    for d in DEMOS {
        renderer.ensure_pipeline(d.id)?;
    }
    Ok(())
}

/// Render using the global cached renderer. Safe to call from a background thread.
pub fn render_png_cached(
    demo: &str,
    output: &PathBuf,
    width: u32,
    height: u32,
) -> Result<String, String> {
    let mut guard = renderer()
        .lock()
        .map_err(|_| "renderer mutex poisoned".to_string())?;
    let renderer = match guard.as_mut() {
        Ok(r) => r,
        Err(e) => return Err(e.clone()),
    };
    renderer.ensure_size(width, height);
    renderer.render_png(demo, output)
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

const JULIA_WGSL: &str = r#"
struct VsOut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex fn vs_main(@builtin(vertex_index) vid: u32) -> VsOut {
  var pos = array<vec2<f32>,3>(vec2<f32>(-1.0,-3.0), vec2<f32>(3.0,1.0), vec2<f32>(-1.0,1.0));
  let p = pos[vid]; var out: VsOut; out.pos = vec4<f32>(p,0.0,1.0); out.uv = p; return out;
}
@fragment fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
  let c = vec2<f32>(-0.70176, -0.3842);
  var z = in.uv * vec2<f32>(1.4, 1.0);
  var i: u32 = 0u; let max_iter: u32 = 140u;
  loop { if (i >= max_iter) { break; }
    let x = (z.x*z.x - z.y*z.y) + c.x;
    let y = (2.0*z.x*z.y) + c.y;
    z = vec2<f32>(x,y);
    if (dot(z,z) > 4.0) { break; }
    i = i + 1u;
  }
  if (i == max_iter) { return vec4<f32>(0.01,0.01,0.02,1.0); }
  let t = f32(i) / f32(max_iter);
  let col = 0.5 + 0.5*cos(6.28318*(vec3<f32>(0.1,0.25,0.6) + t*2.0 + vec3<f32>(0.0,0.15,0.25)));
  let glow = 0.3 + 0.7 * t;
  return vec4<f32>(col * glow, 1.0);
}
"#;

const PLASMA_WGSL: &str = r#"
struct VsOut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex fn vs_main(@builtin(vertex_index) vid: u32) -> VsOut {
  var pos = array<vec2<f32>,3>(vec2<f32>(-1.0,-3.0), vec2<f32>(3.0,1.0), vec2<f32>(-1.0,1.0));
  let p = pos[vid]; var out: VsOut; out.pos = vec4<f32>(p,0.0,1.0); out.uv = p * 0.5 + vec2<f32>(0.5,0.5); return out;
}
fn palette(t: f32) -> vec3<f32> {
  let a = vec3<f32>(0.5,0.5,0.5);
  let b = vec3<f32>(0.5,0.5,0.5);
  let c = vec3<f32>(1.0,1.0,1.0);
  let d = vec3<f32>(0.0,0.10,0.20);
  return a + b*cos(6.28318*(c*t + d));
}
@fragment fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
  let uv = in.uv * 2.0 - vec2<f32>(1.0,1.0);
  let t = 1.2;
  var v = 0.0;
  v += sin((uv.x*3.0 + t));
  v += sin((uv.y*4.0 - t*1.2));
  v += sin((uv.x+uv.y)*2.5 + t*0.7);
  let r = length(uv);
  v += sin(r*6.0 - t*1.5);
  v = v * 0.25;
  let col = palette(v + 0.5) * (0.55 + 0.45*(1.0 - r*0.4));
  return vec4<f32>(col * 0.9, 1.0);
}
"#;

const METABALLS_WGSL: &str = r#"
struct VsOut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex fn vs_main(@builtin(vertex_index) vid: u32) -> VsOut {
  var pos = array<vec2<f32>,3>(vec2<f32>(-1.0,-3.0), vec2<f32>(3.0,1.0), vec2<f32>(-1.0,1.0));
  let p = pos[vid]; var out: VsOut; out.pos = vec4<f32>(p,0.0,1.0); out.uv = p; return out;
}
@fragment fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
  let uv = in.uv;
  let b1 = vec2<f32>(-0.35, 0.15);
  let b2 = vec2<f32>(0.35, -0.1);
  let b3 = vec2<f32>(0.0, 0.45);
  let b4 = vec2<f32>(-0.1, -0.45);
  let f = 0.06 / (dot(uv-b1,uv-b1)+0.01)
        + 0.05 / (dot(uv-b2,uv-b2)+0.01)
        + 0.04 / (dot(uv-b3,uv-b3)+0.01)
        + 0.035/(dot(uv-b4,uv-b4)+0.01);
  let edge = smoothstep(0.9, 1.05, f);
  let inner = smoothstep(1.0, 2.2, f);
  let bg = vec3<f32>(0.015,0.018,0.03) + vec3<f32>(0.02,0.03,0.05)*(1.0-length(uv)*0.4);
  let col1 = vec3<f32>(0.2,0.9,1.0);
  let col2 = vec3<f32>(0.9,0.3,1.0);
  let grad = mix(col1, col2, clamp(uv.y*0.5+0.5,0.0,1.0));
  let glow = exp(-3.0*abs(f-1.0)) * 0.8;
  let fill = grad * (0.15 + inner*0.7);
  let c = bg + fill + grad*glow + edge*0.15;
  return vec4<f32>(c, 1.0);
}
"#;

const VORONOI_WGSL: &str = r#"
struct VsOut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex fn vs_main(@builtin(vertex_index) vid: u32) -> VsOut {
  var pos = array<vec2<f32>,3>(vec2<f32>(-1.0,-3.0), vec2<f32>(3.0,1.0), vec2<f32>(-1.0,1.0));
  let p = pos[vid]; var out: VsOut; out.pos = vec4<f32>(p,0.0,1.0); out.uv = p*0.5 + vec2<f32>(0.5,0.5); return out;
}
fn hash2(p: vec2<f32>) -> vec2<f32> {
  let n = sin(vec2<f32>(dot(p, vec2<f32>(127.1,311.7)), dot(p, vec2<f32>(269.5,183.3)))) * 43758.5453;
  return fract(n);
}
@fragment fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
  let uv = in.uv * 6.0;
  let g = floor(uv);
  let f = fract(uv);
  var md = 8.0;
  var md2 = 8.0;
  var cell = vec2<f32>(0.0,0.0);
  for (var y: i32 = -1; y <= 1; y = y + 1) {
    for (var x: i32 = -1; x <= 1; x = x + 1) {
      let o = vec2<f32>(f32(x), f32(y));
      let h = hash2(g + o);
      let r = o + h - f;
      let d = dot(r,r);
      if (d < md) { md2 = md; md = d; cell = g + o; }
      else if (d < md2) { md2 = d; }
    }
  }
  let edge = md2 - md;
  let h = hash2(cell);
  let base = 0.4 + 0.6*cos(6.28318*(vec3<f32>(0.0,0.33,0.67) + h.x*0.8));
  let col = base * (0.35 + 0.65*sqrt(md)) + vec3<f32>(0.9,0.95,1.0) * (1.0 - smoothstep(0.0, 0.08, edge));
  return vec4<f32>(col * 0.75, 1.0);
}
"#;

const STARFIELD_WGSL: &str = r#"
struct VsOut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex fn vs_main(@builtin(vertex_index) vid: u32) -> VsOut {
  var pos = array<vec2<f32>,3>(vec2<f32>(-1.0,-3.0), vec2<f32>(3.0,1.0), vec2<f32>(-1.0,1.0));
  let p = pos[vid]; var out: VsOut; out.pos = vec4<f32>(p,0.0,1.0); out.uv = p; return out;
}
fn hash21(p: vec2<f32>) -> f32 {
  return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453123);
}
@fragment fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
  let uv = in.uv;
  var col = vec3<f32>(0.01,0.015,0.03);
  // nebula tint
  let n = 0.5 + 0.5*sin(uv.x*2.0 + 1.2) * cos(uv.y*1.7 - 0.4);
  col += vec3<f32>(0.08,0.04,0.12) * n * 0.25;
  // layered stars
  for (var layer: i32 = 0; layer < 3; layer = layer + 1) {
    let scale = 18.0 + f32(layer)*14.0;
    let gv = uv * scale;
    let cell = floor(gv);
    let f = fract(gv) - vec2<f32>(0.5,0.5);
    let rnd = hash21(cell + vec2<f32>(f32(layer)*13.0, 7.0));
    let pos = (vec2<f32>(hash21(cell*1.3), hash21(cell*2.1)) - vec2<f32>(0.5,0.5)) * 0.7;
    let d = length(f - pos);
    let star = smoothstep(0.08 - f32(layer)*0.01, 0.0, d) * step(0.78 + f32(layer)*0.05, rnd);
    let tint = mix(vec3<f32>(0.8,0.9,1.0), vec3<f32>(1.0,0.8,0.6), hash21(cell*3.7));
    col += tint * star * (0.8 + f32(layer)*0.3);
  }
  // vignette
  col *= 1.0 - smoothstep(0.4, 1.2, length(uv));
  return vec4<f32>(col, 1.0);
}
"#;

const RIPPLES_WGSL: &str = r#"
struct VsOut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex fn vs_main(@builtin(vertex_index) vid: u32) -> VsOut {
  var pos = array<vec2<f32>,3>(vec2<f32>(-1.0,-3.0), vec2<f32>(3.0,1.0), vec2<f32>(-1.0,1.0));
  let p = pos[vid]; var out: VsOut; out.pos = vec4<f32>(p,0.0,1.0); out.uv = p; return out;
}
@fragment fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
  let uv = in.uv;
  let c1 = vec2<f32>(-0.35, 0.25);
  let c2 = vec2<f32>(0.45, -0.15);
  let c3 = vec2<f32>(0.0, -0.55);
  let d1 = length(uv-c1);
  let d2 = length(uv-c2);
  let d3 = length(uv-c3);
  let w = sin(d1*22.0)*exp(-2.5*d1) + sin(d2*26.0)*exp(-2.8*d2)*0.8 + sin(d3*18.0)*exp(-2.2*d3)*0.7;
  let n = 0.5 + 0.5*w;
  let base = vec3<f32>(0.01,0.015,0.035);
  let cyan = vec3<f32>(0.1,0.8,1.0);
  let mag = vec3<f32>(1.0,0.25,0.7);
  let col = base + mix(cyan, mag, n) * (0.15 + 0.85*abs(w)) + vec3<f32>(1.0) * pow(max(w,0.0), 8.0) * 0.2;
  return vec4<f32>(col, 1.0);
}
"#;

const HEX_GRID_WGSL: &str = r#"
struct VsOut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex fn vs_main(@builtin(vertex_index) vid: u32) -> VsOut {
  var pos = array<vec2<f32>,3>(vec2<f32>(-1.0,-3.0), vec2<f32>(3.0,1.0), vec2<f32>(-1.0,1.0));
  let p = pos[vid]; var out: VsOut; out.pos = vec4<f32>(p,0.0,1.0); out.uv = p; return out;
}
fn hex_dist(p: vec2<f32>) -> f32 {
  let q = abs(p);
  return max(q.x*0.866025 + q.y*0.5, q.y);
}
@fragment fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
  let uv = in.uv * 5.5;
  // axial-ish hex tiling
  let s = vec2<f32>(1.0, 1.73205);
  var gv = uv;
  let id = floor(gv / s);
  var f = (gv - id*s) - s*0.5;
  // alternate rows offset
  let row = i32(floor(uv.y / 1.73205));
  var p = uv;
  if ((row & 1) == 1) { p.x = p.x - 0.5; }
  let cid = floor(p / s);
  let cf = (p - cid*s) - s*0.5;
  let d = hex_dist(cf);
  let edge = smoothstep(0.52, 0.46, d);
  let glow = exp(-10.0*abs(d-0.48));
  let h = fract(sin(dot(cid, vec2<f32>(12.9898,78.233))) * 43758.5453);
  let base = mix(vec3<f32>(0.02,0.03,0.06), vec3<f32>(0.05,0.08,0.14), h);
  let accent = 0.5 + 0.5*cos(6.28318*(vec3<f32>(0.2,0.5,0.9)*h + vec3<f32>(0.0,0.2,0.4)));
  var col = base * (0.6 + 0.4*edge);
  col += accent * glow * 0.9;
  col += accent * edge * 0.08;
  // vignette
  col *= 1.0 - smoothstep(0.5, 1.3, length(in.uv));
  return vec4<f32>(col, 1.0);
}
"#;
