//! Domain colourings on the GPU (`domain.wgsl`): the [`splinx_math::domain::Accelerator`] the app registers, so a
//! parameter dragged on the canvas recolours a full-screen picture within a frame. The shader's functions are written
//! from the compiled programs ([`splinx_math::wgsl`]); a pipeline is built once per set of formulas and kept. Marks
//! (zeros and poles) are found and drawn on the CPU, as there. Exports colour on the CPU.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex, OnceLock};

use splinx_math::domain::{Domain, Modulus, View, draw_marks, lut};
use wgpu::util::DeviceExt;

use crate::{Tracer, bytes_f32, tracer};

/// The most formula sets whose pipelines are kept.
const KEEP: usize = 32;

struct Pipes {
    values: wgpu::ComputePipeline,
    colour: wgpu::ComputePipeline,
    layout: wgpu::BindGroupLayout,
}

/// The shader for `d`'s functions (parameters of function k from `P[16 k]`).
pub fn shader(d: &Domain) -> String {
    let mut fns = String::new();
    let mut fk = String::from("fn fk(k: u32, z: vec2<f32>) -> vec2<f32> {\n    switch k {\n");
    for (k, (prog, _)) in d.functions.iter().enumerate() {
        fns.push_str(&splinx_math::wgsl::function(prog, &format!("f{k}"), "P", 16 * k));
        fk.push_str(&format!("        case {k}u: {{ return f{k}(z); }}\n"));
    }
    fk.push_str("        default: { return f0(z); }\n    }\n}\n");
    fns.push_str(&fk);
    include_str!("domain.wgsl").replace("// PRELUDE\n", splinx_math::wgsl::PRELUDE).replace("// FUNCTIONS\n", &fns)
}

impl Pipes {
    fn new(t: &Tracer, src: &str) -> Option<Pipes> {
        let d = &t.device;
        let scope = d.push_error_scope(wgpu::ErrorFilter::Validation);
        let module = d.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("domain"), source: wgpu::ShaderSource::Wgsl(src.into()) });
        let entry = |binding: u32, ty: wgpu::BufferBindingType| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        };
        let layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("domain"),
            entries: &[
                entry(0, wgpu::BufferBindingType::Uniform),
                entry(1, wgpu::BufferBindingType::Storage { read_only: true }),
                entry(2, wgpu::BufferBindingType::Storage { read_only: true }),
                entry(3, wgpu::BufferBindingType::Storage { read_only: false }),
                entry(4, wgpu::BufferBindingType::Storage { read_only: false }),
            ],
        });
        let pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("domain"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let make = |entry: &str| {
            d.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("domain"),
                layout: Some(&pl),
                module: &module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let (values, colour) = (make("values"), make("colour"));
        if let Some(e) = pollster::block_on(scope.pop()) {
            eprintln!("splinx-gpu: a domain colouring's shader didn't build here: {e}");
            return None;
        }
        Some(Pipes { values, colour, layout })
    }
}

/// The pipelines for a shader, built on first use (None: it didn't build; asked once).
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

/// The GPU as the domain colouring's accelerator.
pub struct DomainGpu;

impl splinx_math::domain::Accelerator for DomainGpu {
    fn render(&self, d: &Domain, v: &View) -> Option<Vec<u8>> {
        let t = tracer()?;
        let mut rgba = colour(t, d, v)?;
        draw_marks(&mut rgba, v, &d.marks(v), &d.look);
        Some(rgba)
    }
}

/// `d` coloured over `v` on `t`'s GPU, without marks (None: too large, or it failed).
pub fn colour(t: &Tracer, d: &Domain, v: &View) -> Option<Vec<u8>> {
    if v.w == 0 || v.h == 0 || d.functions.is_empty() || d.functions.len() > 17 {
        return None;
    }
    let dev = &t.device;
    let limits = dev.limits();
    let (w, h) = (u64::from(v.w), u64::from(v.h));
    let vals_size = (w + 2) * (h + 2) * 8;
    let out_size = w * h * 4;
    if vals_size > limits.max_storage_buffer_binding_size || out_size > limits.max_storage_buffer_binding_size {
        return None;
    }
    let groups = |n: u64| n.div_ceil(8);
    if groups(w + 2) > u64::from(limits.max_compute_workgroups_per_dimension)
        || groups(h + 2) > u64::from(limits.max_compute_workgroups_per_dimension)
    {
        return None;
    }
    let pipes = pipes(t, &shader(d))?;
    // the step as (function before, share of the next), as Domain::value_with
    let last = d.functions.len() - 1;
    let s = if d.step.is_finite() { d.step.clamp(0.0, last as f64) } else { 0.0 };
    let k = (s.floor() as usize).min(last.saturating_sub(1));
    let mix = if last == 0 { 0.0 } else { s - k as f64 };
    let look = &d.look;
    let modulus = match look.modulus {
        Modulus::Lines => 0u32,
        Modulus::Shade => 1,
        Modulus::None => 2,
    };
    let bg = look.background.map(f32::from);
    let mut ubytes = bytes_f32([v.x0 as f32, v.y1 as f32, v.du as f32, v.ppt as f32]);
    ubytes.extend(crate::bytes_u32([v.w, v.h, k as u32]));
    ubytes.extend(bytes_f32([
        mix as f32,
        look.base.ln() as f32,
        look.phase_lines as f32,
        look.line_width as f32,
        look.strength as f32,
        look.brightness as f32,
    ]));
    ubytes.extend(crate::bytes_u32([modulus, 0, 0]));
    ubytes.extend(bytes_f32([bg[0], bg[1], bg[2], 255.0]));
    let mut params = vec![0f32; 4 * 16 * d.functions.len()];
    for (j, (_, vals)) in d.functions.iter().enumerate() {
        for (i, c) in vals.iter().enumerate().take(16) {
            let at = 4 * (16 * j + i);
            if let Some(p) = params.get_mut(at..at + 2) {
                p.copy_from_slice(&[c.re as f32, c.im as f32]);
            }
        }
    }
    let table: Vec<f32> = lut(look.palette).iter().flat_map(|c| [f32::from(c[0]), f32::from(c[1]), f32::from(c[2]), 255.0]).collect();
    let scope = dev.push_error_scope(wgpu::ErrorFilter::Validation);
    let init =
        |label: &str, contents: &[u8], usage| dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents, usage });
    let ubuf = init("domain uniforms", &ubytes, wgpu::BufferUsages::UNIFORM);
    let pbuf = init("domain params", &bytes_f32(params), wgpu::BufferUsages::STORAGE);
    let lbuf = init("domain lut", &bytes_f32(table), wgpu::BufferUsages::STORAGE);
    let vbuf = dev.create_buffer(&wgpu::BufferDescriptor {
        label: Some("domain values"),
        size: vals_size,
        usage: wgpu::BufferUsages::STORAGE,
        mapped_at_creation: false,
    });
    let obuf = dev.create_buffer(&wgpu::BufferDescriptor {
        label: Some("domain colours"),
        size: out_size,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });
    let back = dev.create_buffer(&wgpu::BufferDescriptor {
        label: Some("domain read-back"),
        size: out_size,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let group = dev.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("domain"),
        layout: &pipes.layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: ubuf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: pbuf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 2, resource: lbuf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 3, resource: vbuf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 4, resource: obuf.as_entire_binding() },
        ],
    });
    let mut enc = dev.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("domain") });
    {
        let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("domain values"), timestamp_writes: None });
        pass.set_pipeline(&pipes.values);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(groups(w + 2) as u32, groups(h + 2) as u32, 1);
    }
    {
        let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("domain colour"), timestamp_writes: None });
        pass.set_pipeline(&pipes.colour);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(groups(w) as u32, groups(h) as u32, 1);
    }
    enc.copy_buffer_to_buffer(&obuf, 0, &back, 0, out_size);
    t.queue.submit([enc.finish()]);
    if pollster::block_on(scope.pop()).is_some() {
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
    use splinx_math::Program;
    use splinx_math::domain::{Domain, Look, Modulus, Palette, View};

    use super::*;

    fn domain(srcs: &[&str], look: Look) -> Domain {
        Domain { functions: srcs.iter().map(|s| (Program::compile(s).unwrap(), vec![])).collect(), step: 0.0, look }
    }

    /// The shader for every built-in, and for a sequence, is valid WGSL (checked by naga, no GPU needed).
    #[test]
    fn shaders_are_valid_for_every_function() {
        let all: Vec<String> = splinx_math::FUNCTIONS
            .iter()
            .map(|(name, n, _)| {
                let args = vec!["z"; *n].join(", ");
                format!("{name}({args})")
            })
            .collect();
        let mut srcs: Vec<&str> = all.iter().map(String::as_str).collect();
        srcs.push("w = z - a; (w^3 - 2w) / (z^2 + 1) + 2^z + z^0.5 + 1e300 * z");
        let module = naga::front::wgsl::parse_str(&shader(&domain(&srcs, Look::default()))).unwrap_or_else(|e| panic!("{e}"));
        naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty()).validate(&module).unwrap();
    }

    /// Mean and largest colour difference (per channel, 0–255) of the GPU's picture from the CPU's.
    fn compare(d: &Domain, v: &View) -> Option<(f64, u32, f64)> {
        let t = tracer()?;
        let gpu = colour(t, d, v)?;
        let mut cpu = d.clone();
        cpu.look.marks = false;
        let cpu = cpu.render(v)?;
        let diffs: Vec<u32> = gpu.iter().zip(&cpu).map(|(a, b)| u32::from(a.abs_diff(*b))).collect();
        let mean = diffs.iter().map(|d| f64::from(*d)).sum::<f64>() / diffs.len() as f64;
        // share of pixels more than 8 off in some channel
        let off = diffs.chunks(4).filter(|p| p.iter().any(|d| *d > 8)).count() as f64 / (diffs.len() / 4) as f64;
        Some((mean, diffs.into_iter().max().unwrap_or(0), off))
    }

    /// The GPU colours as the CPU does, within single precision: a fraction of a level on average, and only pixels on
    /// a phase-table step, a line's edge or right at a pole more than a few levels off. Skipped without a GPU.
    #[test]
    fn gpu_matches_the_cpu() {
        let v = View { x0: -2.4, y1: 1.35, du: 4.8 / 320.0, w: 320, h: 180, ppt: 1.5 };
        let cases: Vec<(Vec<&str>, Look)> = vec![
            (vec!["(z^2 - 1)/(z^2 + 1)"], Look::default()),
            (vec!["exp(z) * sin(z) + 1/z"], Look { phase_lines: 6, ..Look::default() }),
            (vec!["gamma(z)"], Look { palette: Palette::Perceptual, modulus: Modulus::Shade, ..Look::default() }),
            (vec!["log(z) * sqrt(z)"], Look { palette: Palette::Classic, ..Look::default() }),
            (vec!["zeta(z + 0.5)"], Look::default()),
            (vec!["z", "z^3 - 1"], Look::default()),
        ];
        for (srcs, look) in cases {
            let mut d = domain(&srcs, look);
            d.step = 0.4;
            let Some((mean, max, off)) = compare(&d, &v) else {
                eprintln!("no GPU here: skipped");
                return;
            };
            eprintln!("{srcs:?}: mean {mean:.3}, max {max}, {:.3}% off", off * 100.0);
            assert!(mean < 0.05 && off < 0.001, "{srcs:?}: mean {mean:.3}, max {max}, {:.2}% of pixels off", off * 100.0);
        }
    }

    /// ms per frame on the GPU at 1080p, read back included (run with `--ignored --nocapture`, release).
    #[test]
    #[ignore]
    fn bench_gpu() {
        let Some(t) = tracer() else {
            eprintln!("no GPU here");
            return;
        };
        eprintln!("{}", t.name);
        for src in ["(z^2 - 1)/(z^2 + 1)", "exp(z) * sin(z) + 1/z", "gamma(z)", "zeta(z)"] {
            let d = domain(&[src], Look::default());
            let v = View { x0: -4.0, y1: 2.25, du: 8.0 / 1920.0, w: 1920, h: 1080, ppt: 1.0 };
            let _ = colour(t, &d, &v);
            let n = 10;
            let start = std::time::Instant::now();
            for _ in 0..n {
                let _ = colour(t, &d, &v);
            }
            println!("1920x1080 {src:24} {:7.2} ms", start.elapsed().as_secs_f64() * 1000.0 / f64::from(n));
        }
    }
}
