//! Splinx on the GPU. Domain colourings are coloured here too ([`domain`]), and particles carried by a field are moved
//! and drawn ([`advect`]). [`Tracer`] runs the ray tracer's path tracing ([`splinx_three::trace::render`]) in a compute
//! shader: the same scene, view, lights and materials, the same steps (see `trace.wgsl`), in single precision, many
//! times faster. Its samples go into the same [`Film`], so tone mapping and the denoiser are shared.
//!
//! Where the GPU has ray tracing hardware and wgpu offers it (ray queries: Apple silicon's Metal, recent Vulkan and
//! DirectX 12 GPUs), rays are traced by it (`walk_rq.wgsl`); elsewhere the kernel walks its own hierarchy in software
//! (`walk_bvh.wgsl`). The rest of the kernel (`trace.wgsl`) is the same for both.
//!
//! A scene the GPU can't render as the CPU would ([`splinx_three::trace::flat::supported`]), or a machine without a
//! usable GPU, gets None/false and renders on the CPU as before. The CPU stays the reference for exports (bit for
//! bit the same on every machine); the GPU is for seeing it now.

use std::sync::{Arc, Mutex, OnceLock, Weak};

pub mod advect;
pub mod domain;

use splinx_three::trace::flat::{self, Flat, Params};
use splinx_three::trace::{Accelerator, Film, TraceLights, TraceOptions, TraceScene, TraceView};
use wgpu::util::DeviceExt;

/// The kernel with its way of walking the scene: hardware ray queries or the hierarchy in software.
fn shader(hardware: bool) -> String {
    let core = include_str!("trace.wgsl");
    if hardware {
        format!("enable wgpu_ray_query;\n{}", core.replace("// WALK\n", include_str!("walk_rq.wgsl")))
    } else {
        core.replace("// WALK\n", include_str!("walk_bvh.wgsl"))
    }
}
/// Bytes per pixel of the sums the kernel writes (12 floats).
const PX_BYTES: u64 = 48;
/// Bindings of the scene's arrays, in the shader's order (the uniform block is 9, the sums 10).
const ARRAYS: u32 = 9;
/// The suns' binding (made per pass).
const SUNS: u32 = 5;

/// The GPU and the path tracer compiled for it.
pub struct Tracer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::ComputePipeline,
    layout: wgpu::BindGroupLayout,
    /// The adapter's name and backend, for the record.
    pub name: String,
    /// Rays traced by the GPU's ray tracing hardware (else the hierarchy is walked in software).
    pub hardware: bool,
}

/// A scene's arrays on the GPU (made once per scene and lights; the view changes per pass).
pub struct GpuScene {
    buffers: Vec<wgpu::Buffer>,
    /// With ray tracing hardware: the scene's acceleration structure (its one instance's triangles kept alongside).
    accel: Option<(wgpu::Tlas, wgpu::Blas)>,
    base: Params,
    /// Pixel sums and their read-back copy, kept for the size last rendered.
    target: Mutex<Option<(u64, wgpu::Buffer, wgpu::Buffer)>>,
}

/// The machine's GPU tracer, made on first use (None: no usable GPU; the CPU renders).
pub fn tracer() -> Option<&'static Tracer> {
    static T: OnceLock<Option<Tracer>> = OnceLock::new();
    T.get_or_init(|| if std::env::var_os("SPLINX_NO_GPU").is_some() { None } else { Tracer::new() }).as_ref()
}

fn bytes_u32(v: impl IntoIterator<Item = u32>) -> Vec<u8> {
    v.into_iter().flat_map(u32::to_le_bytes).collect()
}

fn bytes_f32(v: impl IntoIterator<Item = f32>) -> Vec<u8> {
    v.into_iter().flat_map(f32::to_le_bytes).collect()
}

impl Tracer {
    /// The GPU, if there is one that can run the kernel: with its ray tracing hardware where it has some (unless
    /// `SPLINX_GPU_SOFTWARE` is set), else walking the hierarchy in software.
    pub fn new() -> Option<Tracer> {
        Tracer::with(std::env::var_os("SPLINX_GPU_SOFTWARE").is_none())
    }

    /// The GPU's tracer, with its ray tracing hardware only if `hardware` (and it has some).
    pub fn with(hardware: bool) -> Option<Tracer> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let adapter = pollster::block_on(
            instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, ..Default::default() }),
        )
        .ok()?;
        // A software rasteriser (llvmpipe, lavapipe, WARP) is slower than the CPU renderer, and wgpu's GL backend on one
        // times out locking its context when several threads render at once: the CPU renders instead.
        if adapter.get_info().device_type == wgpu::DeviceType::Cpu {
            return None;
        }
        let hardware = hardware && adapter.features().contains(wgpu::Features::EXPERIMENTAL_RAY_QUERY);
        if hardware && let Some(t) = Tracer::make(&adapter, true) {
            return Some(t);
        }
        Tracer::make(&adapter, false)
    }

    fn make(adapter: &wgpu::Adapter, hardware: bool) -> Option<Tracer> {
        let have = adapter.limits();
        // ten storage arrays in one stage, and arrays as large as the adapter allows
        if have.max_storage_buffers_per_shader_stage < 10 {
            return None;
        }
        let mut limits = wgpu::Limits {
            max_storage_buffers_per_shader_stage: 10,
            max_storage_buffer_binding_size: have.max_storage_buffer_binding_size,
            max_buffer_size: have.max_buffer_size,
            ..wgpu::Limits::default()
        };
        let mut features = wgpu::Features::empty();
        let mut experimental = wgpu::ExperimentalFeatures::disabled();
        if hardware {
            limits = limits.using_acceleration_structure_values(have.clone());
            features |= wgpu::Features::EXPERIMENTAL_RAY_QUERY;
            // SAFETY: wgpu's ray queries are marked experimental: they may still have bugs. The one place Splinx opts
            // in (allowed by the owner for ray tracing hardware); everything they render is checked against the CPU in
            // the tests, and without them (or if any step fails) the software walk renders instead.
            #[allow(unsafe_code)]
            {
                experimental = unsafe { wgpu::ExperimentalFeatures::enabled() };
            }
        }
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("splinx-gpu"),
            required_features: features,
            required_limits: limits,
            experimental_features: experimental,
            ..Default::default()
        }))
        .ok()?;
        // a GPU that can't take the kernel (a driver's shader compiler failing) leaves the work to the CPU, never a crash
        device.on_uncaptured_error(std::sync::Arc::new(|e| eprintln!("splinx-gpu: {e}")));
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let module = device
            .create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("trace"), source: wgpu::ShaderSource::Wgsl(shader(hardware).into()) });
        let storage = |binding: u32, read_only: bool| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only }, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        };
        let mut entries: Vec<_> = (0..ARRAYS).map(|b| storage(b, true)).collect();
        if hardware {
            entries[0].ty = wgpu::BindingType::AccelerationStructure { vertex_return: false };
        }
        entries.push(wgpu::BindGroupLayoutEntry {
            binding: 9,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        });
        entries.push(storage(10, false));
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("trace"), entries: &entries });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("trace"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("trace"),
            layout: Some(&pl),
            module: &module,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            cache: None,
        });
        if let Some(e) = pollster::block_on(scope.pop()) {
            eprintln!("splinx-gpu: the kernel didn't compile here ({}): {e}", if hardware { "ray queries" } else { "software" });
            return None;
        }
        let info = adapter.get_info();
        let way = if hardware { "ray tracing hardware" } else { "software walk" };
        Some(Tracer { device, queue, pipeline, layout, name: format!("{} ({:?}, {way})", info.name, info.backend), hardware })
    }

    /// The scene's triangles in an acceleration structure (in the scene's order: a hit's primitive index is the
    /// triangle's), built on the GPU. None if anything fails.
    fn acceleration(&self, f: &Flat) -> Option<(wgpu::Tlas, wgpu::Blas)> {
        // each triangle's corners in input order (the arrays hold them in the hierarchy's leaf order, with the index)
        let n = f.shade.len();
        let mut corners = vec![0f32; n * 9];
        for t in &f.tris {
            let id = t[3].to_bits() as usize;
            if id >= n {
                return None;
            }
            for k in 0..3 {
                corners[id * 9 + k] = t[k];
                corners[id * 9 + 3 + k] = t[k] + t[4 + k];
                corners[id * 9 + 6 + k] = t[k] + t[8 + k];
            }
        }
        let count = u32::try_from(n * 3).ok()?;
        let limits = self.device.limits();
        if u64::from(count / 3) > u64::from(limits.max_blas_primitive_count) {
            return None;
        }
        let scope = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let vertices = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("trace corners"),
            contents: &bytes_f32(corners),
            usage: wgpu::BufferUsages::BLAS_INPUT,
        });
        let size = wgpu::BlasTriangleGeometrySizeDescriptor {
            vertex_format: wgpu::VertexFormat::Float32x3,
            vertex_count: count,
            index_format: None,
            index_count: None,
            // each surface counted once in a shadow ray's walk (its absorption is a factor per surface)
            flags: wgpu::AccelerationStructureGeometryFlags::NO_DUPLICATE_ANY_HIT_INVOCATION,
        };
        let blas = self.device.create_blas(
            &wgpu::CreateBlasDescriptor {
                label: Some("trace scene"),
                flags: wgpu::AccelerationStructureFlags::PREFER_FAST_TRACE,
                update_mode: wgpu::AccelerationStructureUpdateMode::Build,
            },
            wgpu::BlasGeometrySizeDescriptors::Triangles { descriptors: vec![size.clone()] },
        );
        let mut tlas = self.device.create_tlas(&wgpu::CreateTlasDescriptor {
            label: Some("trace scene"),
            max_instances: 1,
            flags: wgpu::AccelerationStructureFlags::PREFER_FAST_TRACE,
            update_mode: wgpu::AccelerationStructureUpdateMode::Build,
        });
        tlas[0] = Some(wgpu::TlasInstance::new(&blas, [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0], 0, 0xff));
        let mut enc = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("trace build") });
        enc.build_acceleration_structures(
            [&wgpu::BlasBuildEntry {
                blas: &blas,
                geometry: wgpu::BlasGeometries::TriangleGeometries(vec![wgpu::BlasTriangleGeometry {
                    size: &size,
                    vertex_buffer: &vertices,
                    first_vertex: 0,
                    vertex_stride: 12,
                    index_buffer: None,
                    first_index: None,
                    transform_buffer: None,
                    transform_buffer_offset: None,
                }]),
            }],
            [&tlas],
        );
        self.queue.submit([enc.finish()]);
        if pollster::block_on(scope.pop()).is_some() {
            return None;
        }
        Some((tlas, blas))
    }

    /// The scene's arrays uploaded (None: the scene needs the CPU).
    pub fn upload(&self, scene: &TraceScene, lights: &TraceLights, options: &TraceOptions) -> Option<GpuScene> {
        let f: Flat = flat::flatten(scene, lights, options)?;
        let arrays: [Vec<u8>; ARRAYS as usize] = [
            bytes_u32(f.nodes.iter().flatten().copied()),
            bytes_f32(f.tris.iter().flatten().copied()),
            bytes_f32(f.shade.iter().flatten().copied()),
            bytes_f32(f.looks.iter().flatten().copied()),
            bytes_f32(f.emitters.iter().flatten().copied()),
            bytes_f32(f.suns.iter().flatten().copied()),
            bytes_f32(f.env_px.iter().flatten().copied()),
            bytes_f32(f.env_rows.iter().copied()),
            bytes_f32(f.env_cols.iter().copied()),
        ];
        let max = self.device.limits().max_storage_buffer_binding_size;
        if arrays.iter().any(|a| a.len() as u64 > max) {
            return None;
        }
        let buffers = arrays
            .iter()
            .map(|a| {
                self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("trace scene"),
                    contents: a,
                    usage: wgpu::BufferUsages::STORAGE,
                })
            })
            .collect();
        let accel = if self.hardware { Some(self.acceleration(&f)?) } else { None };
        Some(GpuScene { buffers, accel, base: f.params, target: Mutex::new(None) })
    }

    /// Add `samples` samples per pixel of `scene` seen through `view` to `film`. False (and nothing added) when the
    /// GPU failed; the caller renders on the CPU then.
    pub fn render(&self, scene: &GpuScene, view: &TraceView, lights: &TraceLights, options: &TraceOptions, film: &mut Film, samples: u32) -> bool {
        let region = film.region;
        let pixels = u64::from(region.w) * u64::from(region.h);
        if pixels == 0 || samples == 0 {
            return true;
        }
        let size = pixels * PX_BYTES;
        if size > self.device.limits().max_storage_buffer_binding_size {
            return false;
        }
        let params = flat::pass_params(&scene.base, view, lights, options, &region, film.samples, samples);
        // the suns turn with the view: theirs is the one array made each pass
        let (suns, _) = flat::suns(lights);
        let suns = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("trace suns"),
            contents: &bytes_f32(suns.iter().flatten().copied()),
            usage: wgpu::BufferUsages::STORAGE,
        });
        let uniform = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("trace params"),
            contents: &params.bytes(),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let Ok(mut target) = scene.target.lock() else { return false };
        if target.as_ref().is_none_or(|t| t.0 != size) {
            let sums = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("trace sums"),
                size,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            });
            let back = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("trace read-back"),
                size,
                usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            *target = Some((size, sums, back));
        }
        let Some((_, sums, back)) = target.as_ref() else { return false };
        let mut entries: Vec<wgpu::BindGroupEntry> =
            scene.buffers.iter().enumerate().map(|(i, b)| wgpu::BindGroupEntry { binding: i as u32, resource: b.as_entire_binding() }).collect();
        entries[SUNS as usize] = wgpu::BindGroupEntry { binding: SUNS, resource: suns.as_entire_binding() };
        if let Some((tlas, _)) = &scene.accel {
            entries[0] = wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::AccelerationStructure(tlas) };
        }
        entries.push(wgpu::BindGroupEntry { binding: 9, resource: uniform.as_entire_binding() });
        entries.push(wgpu::BindGroupEntry { binding: 10, resource: sums.as_entire_binding() });
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("trace"), layout: &self.layout, entries: &entries });
        let mut enc = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("trace") });
        {
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("trace"), timestamp_writes: None });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.dispatch_workgroups(region.w.div_ceil(8), region.h.div_ceil(8), 1);
        }
        enc.copy_buffer_to_buffer(sums, 0, back, 0, size);
        self.queue.submit([enc.finish()]);
        let (tx, rx) = std::sync::mpsc::channel();
        back.map_async(wgpu::MapMode::Read, .., move |r| {
            let _ = tx.send(r.is_ok());
        });
        if self.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).is_err() || !rx.recv().unwrap_or(false) {
            return false;
        }
        let px: Vec<[f32; 12]> = {
            let Ok(data) = back.get_mapped_range(..) else {
                back.unmap();
                return false;
            };
            data.as_chunks::<48>()
                .0
                .iter()
                .map(|c| std::array::from_fn(|k| f32::from_le_bytes([c[4 * k], c[4 * k + 1], c[4 * k + 2], c[4 * k + 3]])))
                .collect()
        };
        back.unmap();
        film.add_sums(&px, samples)
    }
}

/// Let the canvas render ray-traced solids, and splat scenes their soft renders, on the GPU: registers an [`Accel`]
/// and the [`splat::Splatter`], and gets the GPU ready (the kernel
/// compiled) off the calling thread, so the first ray-traced frame doesn't wait for it.
pub fn register() {
    splinx_three::trace::set_accelerator(Box::new(Accel::new()));
    splinx_splat::set_accelerator(Box::new(splat::Splatter));
    splinx_math::domain::set_accelerator(Box::new(domain::DomainGpu));
    splinx_math::particles::set_accelerator(Box::new(advect::ParticlesGpu));
    std::thread::spawn(|| {
        let _ = tracer();
    });
}

/// The GPU as the ray tracer's [`Accelerator`]: each scene's arrays uploaded once and kept while it is shown (a few
/// scenes at a time), the passes rendered on the GPU. Register it with [`splinx_three::trace::set_accelerator`].
pub struct Accel {
    kept: Mutex<Vec<Kept>>,
}

/// A scene uploaded: the scene it came from (to tell it is still the same), what else went into its arrays, and them.
struct Kept {
    scene: Weak<TraceScene>,
    key: u64,
    /// None: the GPU can't render this scene (asked once).
    gpu: Option<Arc<GpuScene>>,
}

/// Scenes kept on the GPU at once.
const KEEP: usize = 6;

impl Accel {
    pub fn new() -> Accel {
        Accel { kept: Mutex::new(Vec::new()) }
    }
}

impl Default for Accel {
    fn default() -> Self {
        Accel::new()
    }
}

/// What besides the scene goes into its arrays: the environment's image, the lighting's gloss, the options.
fn arrays_key(lights: &TraceLights, options: &TraceOptions) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    lights.environment.as_ref().map(|e| Arc::as_ptr(e) as usize).hash(&mut h);
    flat::gloss(lights).map(f64::to_bits).hash(&mut h);
    (options.bounces, options.seed, options.caustics.is_some(), options.catcher.is_some()).hash(&mut h);
    h.finish()
}

impl Accelerator for Accel {
    fn render(&self, scene: &Arc<TraceScene>, view: &TraceView, lights: &TraceLights, options: &TraceOptions, film: &mut Film, samples: u32) -> bool {
        let Some(t) = tracer() else { return false };
        let key = arrays_key(lights, options);
        let gpu = {
            let Ok(mut kept) = self.kept.lock() else { return false };
            kept.retain(|k| k.scene.strong_count() > 0);
            match kept.iter().position(|k| k.key == key && k.scene.upgrade().is_some_and(|s| Arc::ptr_eq(&s, scene))) {
                Some(i) => {
                    // most recently used last
                    let k = kept.remove(i);
                    let gpu = k.gpu.clone();
                    kept.push(k);
                    gpu
                }
                None => {
                    let gpu = t.upload(scene, lights, options).map(Arc::new);
                    if kept.len() >= KEEP {
                        kept.remove(0);
                    }
                    kept.push(Kept { scene: Arc::downgrade(scene), key, gpu: gpu.clone() });
                    gpu
                }
            }
        };
        gpu.is_some_and(|g| t.render(&g, view, lights, options, film, samples))
    }
}

pub mod splat;

#[cfg(test)]
mod tests;
