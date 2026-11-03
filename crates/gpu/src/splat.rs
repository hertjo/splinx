//! Gaussian splats composited on the GPU (`splat.wgsl`): the [`splinx_splat::Accelerator`] the app registers, so a
//! splat scene's soft render takes a moment instead of seconds. The splats are sorted by depth here and drawn front to
//! back into a half-float target; the result is encoded as the CPU encodes it.

use std::sync::OnceLock;

use splinx_splat::{Image, Projected};
use wgpu::util::DeviceExt;

use crate::{Tracer, tracer};

/// The splat pipeline on the tracer's GPU.
pub(crate) struct Pipe {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
}

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

impl Pipe {
    fn new(t: &Tracer) -> Option<Pipe> {
        let d = &t.device;
        let scope = d.push_error_scope(wgpu::ErrorFilter::Validation);
        let module = d.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("splats"),
            source: wgpu::ShaderSource::Wgsl(include_str!("splat.wgsl").into()),
        });
        let entry = |binding: u32, ty: wgpu::BufferBindingType, visibility: wgpu::ShaderStages| wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty: wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        };
        let both = wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT;
        let layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("splats"),
            entries: &[
                entry(0, wgpu::BufferBindingType::Storage { read_only: true }, both),
                entry(1, wgpu::BufferBindingType::Uniform, wgpu::ShaderStages::VERTEX),
            ],
        });
        let pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("splats"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        // front to back, "under": what is there already (coverage A) lets 1 − A of the new splat through
        let under = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::OneMinusDstAlpha,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let pipeline = d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("splats"),
            layout: Some(&pl),
            vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: FORMAT,
                    blend: Some(wgpu::BlendState { color: under, alpha: under }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        if let Some(e) = pollster::block_on(scope.pop()) {
            eprintln!("splinx-gpu: the splat pipeline didn't build here: {e}");
            return None;
        }
        Some(Pipe { pipeline, layout })
    }
}

/// A half-precision float's value.
fn half(bits: u16) -> f32 {
    let sign = if bits & 0x8000 != 0 { -1.0 } else { 1.0 };
    let exp = i32::from((bits >> 10) & 0x1f);
    let frac = f32::from(bits & 0x3ff);
    match exp {
        0 => sign * frac * (2.0f32).powi(-24),
        31 => {
            if frac == 0.0 {
                sign * f32::INFINITY
            } else {
                f32::NAN
            }
        }
        _ => sign * (1.0 + frac / 1024.0) * (2.0f32).powi(exp - 15),
    }
}

/// The GPU as the splat renderer's accelerator.
pub struct Splatter;

impl splinx_splat::Accelerator for Splatter {
    fn composite(&self, splats: &[Projected], width: u32, height: u32, background: Option<[f32; 3]>) -> Option<Image> {
        let t = tracer()?;
        composite(t, splats, width, height, background)
    }
}

/// `splats` composited on `t`'s GPU (None: too large for it, or it failed).
pub fn composite(t: &Tracer, splats: &[Projected], width: u32, height: u32, background: Option<[f32; 3]>) -> Option<Image> {
    static PIPE: OnceLock<Option<Pipe>> = OnceLock::new();
    let pipe = PIPE.get_or_init(|| Pipe::new(t)).as_ref()?;
    let d = &t.device;
    let limits = d.limits();
    if width == 0 || height == 0 || width > limits.max_texture_dimension_2d || height > limits.max_texture_dimension_2d {
        return None;
    }
    // front to back
    let mut order: Vec<&Projected> = splats.iter().filter(|p| p.depth.is_finite()).collect();
    order.sort_unstable_by(|a, b| a.depth.total_cmp(&b.depth));
    let mut data: Vec<f32> = Vec::with_capacity(order.len().max(1) * 12);
    for p in &order {
        let (ex, ey) = (3.0 * p.cov[0].max(0.0).sqrt(), 3.0 * p.cov[2].max(0.0).sqrt());
        if !(ex.is_finite() && ey.is_finite()) {
            continue;
        }
        // the box grown by a pixel so every pixel whose centre the CPU would shade is covered
        data.extend([
            p.mean[0],
            p.mean[1],
            ex + 1.0,
            ey + 1.0,
            p.conic[0],
            p.conic[1],
            p.conic[2],
            p.opacity,
            p.colour[0],
            p.colour[1],
            p.colour[2],
            0.0,
        ]);
    }
    let count = (data.len() / 12) as u32;
    if data.is_empty() {
        data.resize(12, 0.0);
    }
    let bytes: Vec<u8> = data.iter().flat_map(|v| v.to_le_bytes()).collect();
    if bytes.len() as u64 > limits.max_storage_buffer_binding_size {
        return None;
    }
    let scope = d.push_error_scope(wgpu::ErrorFilter::Validation);
    let buf = d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("splats"), contents: &bytes, usage: wgpu::BufferUsages::STORAGE });
    let size: Vec<u8> = [width as f32, height as f32, 0.0, 0.0].iter().flat_map(|v| v.to_le_bytes()).collect();
    let ubuf =
        d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("splat size"), contents: &size, usage: wgpu::BufferUsages::UNIFORM });
    let group = d.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("splats"),
        layout: &pipe.layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: buf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: ubuf.as_entire_binding() },
        ],
    });
    let texture = d.create_texture(&wgpu::TextureDescriptor {
        label: Some("splats"),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let row = (u64::from(width) * 8).div_ceil(256) * 256;
    let back = d.create_buffer(&wgpu::BufferDescriptor {
        label: Some("splats read-back"),
        size: row * u64::from(height),
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut enc = d.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("splats") });
    {
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("splats"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&pipe.pipeline);
        pass.set_bind_group(0, &group, &[]);
        if count > 0 {
            pass.draw(0..6, 0..count);
        }
    }
    enc.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo { texture: &texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
        wgpu::TexelCopyBufferInfo {
            buffer: &back,
            layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row as u32), rows_per_image: Some(height) },
        },
        wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
    );
    t.queue.submit([enc.finish()]);
    if pollster::block_on(scope.pop()).is_some() {
        return None;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    back.map_async(wgpu::MapMode::Read, .., move |r| {
        let _ = tx.send(r.is_ok());
    });
    if d.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).is_err() || !rx.recv().unwrap_or(false) {
        return None;
    }
    let to8 = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    let bg = background.map(|b| b.map(|c| c.clamp(0.0, 1.0)));
    let mut rgba = vec![0u8; width as usize * height as usize * 4];
    {
        let Ok(data) = back.get_mapped_range(..) else {
            back.unmap();
            return None;
        };
        for y in 0..height as usize {
            let line = &data[y * row as usize..][..width as usize * 8];
            for (x, px) in line.as_chunks::<8>().0.iter().enumerate() {
                let v = |k: usize| half(u16::from_le_bytes([px[2 * k], px[2 * k + 1]]));
                let (c, a) = ([v(0), v(1), v(2)], v(3).clamp(0.0, 1.0));
                let out = match bg {
                    Some(b) => [c[0] + (1.0 - a) * b[0], c[1] + (1.0 - a) * b[1], c[2] + (1.0 - a) * b[2], 1.0],
                    None if a > 1e-6 => [c[0] / a, c[1] / a, c[2] / a, a],
                    None => [0.0; 4],
                };
                let at = (y * width as usize + x) * 4;
                for (o, w) in rgba[at..at + 4].iter_mut().zip(out) {
                    *o = to8(w);
                }
            }
        }
    }
    back.unmap();
    Some(Image { width, height, rgba })
}
