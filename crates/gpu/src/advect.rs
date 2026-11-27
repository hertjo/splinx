//! Particles on the GPU (`advect.wgsl`): the [`splinx_math::particles::Accelerator`] the app registers, so tens of
//! thousands of comets follow a field on the canvas within a frame. Births (each particle's start and birth time)
//! come from the CPU, the same numbers it uses; each GPU thread then integrates its particle from the birth in
//! single precision and draws it into integer sums per pixel, as the CPU's [`splinx_math::particles::render`] does.
//! The field's code is written from its compiled program ([`splinx_math::wgsl::real_function`]); a pipeline is built
//! once per formula and kept. Exports draw on the CPU.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex, OnceLock};

use splinx_math::domain::View;
use splinx_math::particles::{Blend, Look, MAX_STEPS, Swarm, UNIT};
use wgpu::util::DeviceExt;

use crate::{Tracer, bytes_f32, bytes_u32, tracer};

/// The most trail points the GPU keeps per particle (longer trails draw on the CPU).
pub const MAX_KEEP: usize = 64;
/// The most formulas whose pipelines are kept.
const KEEP: usize = 16;

struct Pipes {
    advect: wgpu::ComputePipeline,
    resolve: wgpu::ComputePipeline,
    layout: wgpu::BindGroupLayout,
}

/// The shader for `swarm`'s field (None: it calls something the GPU doesn't have, such as Γ).
pub fn shader(swarm: &Swarm) -> Option<String> {
    let f = splinx_math::wgsl::real_function(swarm.field.program(), "field0", "P", 0)?;
    Some(include_str!("advect.wgsl").replace("// REAL_PRELUDE\n", splinx_math::wgsl::REAL_PRELUDE).replace("// FIELD\n", &f))
}

impl Pipes {
    fn new(t: &Tracer, src: &str) -> Option<Pipes> {
        let d = &t.device;
        let scope = d.push_error_scope(wgpu::ErrorFilter::Validation);
        let module = d.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("advect"), source: wgpu::ShaderSource::Wgsl(src.into()) });
        let entry = |binding: u32, ty: wgpu::BufferBindingType| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        };
        let ro = wgpu::BufferBindingType::Storage { read_only: true };
        let rw = wgpu::BufferBindingType::Storage { read_only: false };
        let layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("advect"),
            entries: &[entry(0, wgpu::BufferBindingType::Uniform), entry(1, ro), entry(2, ro), entry(3, ro), entry(4, rw), entry(5, rw)],
        });
        let pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("advect"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let make = |entry: &str| {
            d.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("advect"),
                layout: Some(&pl),
                module: &module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let (advect, resolve) = (make("advect"), make("resolve"));
        if let Some(e) = pollster::block_on(scope.pop()) {
            eprintln!("splinx-gpu: a particle field's shader didn't build here: {e}");
            return None;
        }
        Some(Pipes { advect, resolve, layout })
    }
}

fn pipes(t: &Tracer, src: &str) -> Option<Arc<Pipes>> {
    static KEPT: OnceLock<Mutex<HashMap<u64, Option<Arc<Pipes>>>>> = OnceLock::new();
    let mut h = std::collections::hash_map::DefaultHasher::new();
    src.hash(&mut h);
    let key = h.finish();
    let kept = KEPT.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(k) = kept.lock()
        && let Some(p) = k.get(&key)
    {
        return p.clone();
    }
    let p = Pipes::new(t, src).map(Arc::new);
    if let Ok(mut k) = kept.lock() {
        if k.len() >= KEEP {
            k.clear();
        }
        k.insert(key, p.clone());
    }
    p
}

/// The GPU as the particles' accelerator.
pub struct ParticlesGpu;

impl splinx_math::particles::Accelerator for ParticlesGpu {
    fn render(&self, swarm: &Swarm, tau: f64, v: &View, look: &Look) -> Option<Vec<u8>> {
        draw(tracer()?, swarm, tau, v, look)
    }
}

/// `swarm` at `tau` drawn over `v` on `t`'s GPU as premultiplied RGBA8 (None: too large, a field the GPU can't
/// compute, given points as seeds with a long trail, or it failed).
pub fn draw(t: &Tracer, swarm: &Swarm, tau: f64, v: &View, look: &Look) -> Option<Vec<u8>> {
    let n = swarm.count.min(splinx_math::particles::MAX_PARTICLES);
    if v.w == 0 || v.h == 0 || n == 0 || !tau.is_finite() {
        return None;
    }
    let dt = if swarm.dt.is_finite() && swarm.dt > 0.0 { swarm.dt } else { 0.01 };
    let keep = if swarm.trail.is_finite() && swarm.trail > 0.0 { (swarm.trail / dt + 1e-9).floor() as usize } else { 0 };
    if keep > MAX_KEEP {
        return None;
    }
    // f32 times: a frame far from its births would lose its steps' precision
    let life = if swarm.life.is_finite() && swarm.life > 0.0 { swarm.life } else { 0.0 };
    let span = if life > 0.0 { life } else { tau - swarm.t0 };
    if span.is_nan() || span / dt > MAX_STEPS as f64 || tau.abs() > 1e5 {
        return None;
    }
    let dev = &t.device;
    let limits = dev.limits();
    let (w, h) = (u64::from(v.w), u64::from(v.h));
    let sums_size = w * h * 16;
    if sums_size > limits.max_storage_buffer_binding_size || n as u64 * 16 > limits.max_storage_buffer_binding_size {
        return None;
    }
    let groups = |k: u64, g: u64| k.div_ceil(g);
    if groups(n as u64, 64) > u64::from(limits.max_compute_workgroups_per_dimension)
        || groups(w, 8) > u64::from(limits.max_compute_workgroups_per_dimension)
        || groups(h, 8) > u64::from(limits.max_compute_workgroups_per_dimension)
    {
        return None;
    }
    let pipes = pipes(t, &shader(swarm)?)?;
    // births as the CPU has them
    let mut births = Vec::with_capacity(n * 4);
    for i in 0..n {
        let (b, k) = swarm.birth(i, tau);
        let s = swarm.start(i, k);
        // the time from the birth, kept small: births relative to tau
        births.extend([s[0] as f32, s[1] as f32, s[2] as f32, b as f32]);
    }
    let mut ubytes = bytes_u32([
        n as u32,
        keep as u32,
        (span / dt).ceil().min(MAX_STEPS as f64) as u32,
        v.w,
        v.h,
        u32::from(look.blend == Blend::Add),
        u32::from(look.fade),
        u32::from(life > 0.0),
    ]);
    ubytes.extend(bytes_f32([dt as f32, tau as f32, life as f32, UNIT as f32]));
    ubytes.extend(bytes_f32([v.x0 as f32, v.y1 as f32, v.du as f32, v.ppt as f32]));
    ubytes.extend(bytes_f32([look.size as f32, look.width as f32, look.opacity as f32, look.speed_max as f32]));
    let mut params: Vec<f32> = swarm.field.params().iter().flat_map(|p| [*p as f32, 0.0, 0.0, 0.0]).collect();
    if params.is_empty() {
        params = vec![0.0; 4];
    }
    let palette: Vec<u32> =
        (0..256).map(|i| look.palette.get(i).map_or(0xFFFFFF, |c| u32::from(c[0]) | (u32::from(c[1]) << 8) | (u32::from(c[2]) << 16))).collect();
    let scope = dev.push_error_scope(wgpu::ErrorFilter::Validation);
    let init =
        |label: &str, contents: &[u8], usage| dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents, usage });
    let ubuf = init("advect uniforms", &ubytes, wgpu::BufferUsages::UNIFORM);
    let bbuf = init("advect births", &bytes_f32(births), wgpu::BufferUsages::STORAGE);
    let pbuf = init("advect params", &bytes_f32(params), wgpu::BufferUsages::STORAGE);
    let lbuf = init("advect palette", &bytes_u32(palette), wgpu::BufferUsages::STORAGE);
    let sbuf = dev.create_buffer(&wgpu::BufferDescriptor {
        label: Some("advect sums"),
        size: sums_size,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let out_size = w * h * 4;
    let obuf = dev.create_buffer(&wgpu::BufferDescriptor {
        label: Some("advect pixels"),
        size: out_size,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });
    let back = dev.create_buffer(&wgpu::BufferDescriptor {
        label: Some("advect read-back"),
        size: out_size,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let group = dev.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("advect"),
        layout: &pipes.layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: ubuf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: bbuf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 2, resource: pbuf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 3, resource: lbuf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 4, resource: sbuf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 5, resource: obuf.as_entire_binding() },
        ],
    });
    let mut enc = dev.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("advect") });
    enc.clear_buffer(&sbuf, 0, None);
    {
        let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("advect"), timestamp_writes: None });
        pass.set_pipeline(&pipes.advect);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(groups(n as u64, 64) as u32, 1, 1);
    }
    {
        let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("advect resolve"), timestamp_writes: None });
        pass.set_pipeline(&pipes.resolve);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(groups(w, 8) as u32, groups(h, 8) as u32, 1);
    }
    enc.copy_buffer_to_buffer(&obuf, 0, &back, 0, out_size);
    t.queue.submit([enc.finish()]);
    if let Some(e) = pollster::block_on(scope.pop()) {
        eprintln!("splinx-gpu: particles weren't drawn: {e:?}");
        return None;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    back.map_async(wgpu::MapMode::Read, .., move |r| {
        let _ = tx.send(r.is_ok());
    });
    if dev.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).is_err() || !rx.recv().unwrap_or(false) {
        return None;
    }
    let rgba = match back.get_mapped_range(..) {
        Ok(data) => data.to_vec(),
        Err(_) => {
            back.unmap();
            return None;
        }
    };
    back.unmap();
    Some(rgba)
}

#[cfg(test)]
mod tests {
    use splinx_math::field::preset;
    use splinx_math::particles::{Look, Seeding, Swarm, render, typical_speed};

    use super::*;

    fn swarm(name: &str, count: usize, trail: f64) -> Swarm {
        let p = preset(name).unwrap();
        Swarm {
            field: p.field().unwrap(),
            region: p.window,
            z_range: [0.0, 0.0],
            count,
            life: 3.0,
            trail,
            dt: 0.01,
            seed: 3,
            t0: 0.0,
            seeding: Seeding::Region,
        }
    }

    /// The shader of every plane preset is valid WGSL (checked by naga, no GPU needed).
    #[test]
    fn shaders_are_valid_for_every_preset() {
        for p in splinx_math::field::PRESETS {
            let s = Swarm { field: p.field().unwrap(), ..swarm("vortex", 10, 0.2) };
            let src = shader(&s).unwrap();
            let module = naga::front::wgsl::parse_str(&src).unwrap_or_else(|e| panic!("{}: {e}", p.name));
            naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty())
                .validate(&module)
                .unwrap_or_else(|e| panic!("{}: {e:?}", p.name));
        }
        // a field with Γ has no GPU code
        let g = Swarm { field: splinx_math::field::Field::compile("[gamma(x), y]", 2).unwrap(), ..swarm("vortex", 10, 0.2) };
        assert!(shader(&g).is_none());
    }

    /// The GPU draws what the CPU draws, within single precision: the same pixels to a fraction of a level on smooth
    /// fields, the same amount drawn near a singularity. Skipped without a GPU.
    #[test]
    fn gpu_matches_the_cpu() {
        let Some(t) = tracer() else {
            eprintln!("no GPU here: skipped");
            return;
        };
        for name in ["vortex", "pendulum", "dipole"] {
            let s = swarm(name, 4000, 0.3);
            let p = preset(name).unwrap();
            let v = View {
                x0: p.window[0],
                y1: p.window[3],
                du: (p.window[2] - p.window[0]) / 480.0,
                w: 480,
                h: ((p.window[3] - p.window[1]) / (p.window[2] - p.window[0]) * 480.0) as u32,
                ppt: 1.0,
            };
            let look = Look { speed_max: typical_speed(&s.field, s.region, 2.0), ..Look::default() };
            let gpu = draw(t, &s, 2.0, &v, &look).unwrap();
            let cpu = render(&s.frame_fresh(2.0), &v, &look).unwrap();
            let mean_a = |img: &[u8]| img.chunks(4).map(|p| f64::from(p[3])).sum::<f64>() / (img.len() / 4) as f64;
            let diff = gpu.iter().zip(&cpu).map(|(a, b)| f64::from(a.abs_diff(*b))).sum::<f64>() / gpu.len() as f64;
            eprintln!("{name}: mean alpha gpu {:.3}, cpu {:.3}, mean difference {diff:.3}", mean_a(&gpu), mean_a(&cpu));
            assert!((mean_a(&gpu) - mean_a(&cpu)).abs() < 0.02 * mean_a(&cpu).max(1.0), "{name}");
            // near the dipole's charges the field is singular: single and double precision steps send particles
            // apart there, so only the amount drawn is compared
            if name != "dipole" {
                assert!(diff < 1.5, "{name}: {diff}");
            }
        }
    }

    /// ms per frame on the GPU at 1080p, read back included (run with `--ignored --nocapture`, release).
    #[test]
    #[ignore]
    fn bench_gpu_particles() {
        let Some(t) = tracer() else {
            eprintln!("no GPU here");
            return;
        };
        eprintln!("{}", t.name);
        for (n, trail) in [(10_000usize, 0.4), (50_000, 0.4), (100_000, 0.2)] {
            let s = swarm("vortex", n, trail);
            let v = View { x0: -3.2, y1: 1.8, du: 6.4 / 1920.0, w: 1920, h: 1080, ppt: 4.0 };
            let look = Look { speed_max: typical_speed(&s.field, s.region, 0.0), ..Look::default() };
            let _ = draw(t, &s, 10.0, &v, &look);
            let k = 10;
            let start = std::time::Instant::now();
            for j in 0..k {
                let _ = draw(t, &s, 10.0 + f64::from(j) / 60.0, &v, &look);
            }
            println!("{n:6} particles, trail {trail}: {:7.2} ms per 1920×1080 frame", start.elapsed().as_secs_f64() * 1000.0 / f64::from(k));
        }
    }
}
