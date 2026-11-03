// Gaussian splats composited on the GPU as crates/splat/src/render.rs does on the CPU: each splat a quad over its
// 3σ box, drawn front to back, blended with the "under" operator (C += (1 − A) α c, A += (1 − A) α; the target holds
// C and A = 1 − T), α = min(0.99, o · exp(−power)) cut where power > 4.5 and where α < 1/255. Pixel (i, j) is
// sampled at its centre (i + ½, j + ½), as the fragment position is.

struct Splat { mean: vec2f, ext: vec2f, conic: vec3f, opacity: f32, colour: vec3f, pad: f32 }
struct Size { wh: vec2f, pad: vec2f }

@group(0) @binding(0) var<storage, read> splats: array<Splat>;
@group(0) @binding(1) var<uniform> size: Size;

struct Out {
    @builtin(position) pos: vec4f,
    @location(0) @interpolate(flat) index: u32,
}

@vertex
fn vs(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> Out {
    let s = splats[i];
    // two triangles over the box: corners (0,0) (1,0) (0,1) / (0,1) (1,0) (1,1)
    let corner = array<vec2f, 6>(vec2f(-1.0, -1.0), vec2f(1.0, -1.0), vec2f(-1.0, 1.0), vec2f(-1.0, 1.0), vec2f(1.0, -1.0), vec2f(1.0, 1.0));
    let p = s.mean + corner[v] * s.ext;
    return Out(vec4f(p.x / size.wh.x * 2.0 - 1.0, 1.0 - p.y / size.wh.y * 2.0, 0.0, 1.0), i);
}

@fragment
fn fs(o: Out) -> @location(0) vec4f {
    let s = splats[o.index];
    let d = o.pos.xy - s.mean;
    let power = 0.5 * (s.conic.x * d.x * d.x + s.conic.z * d.y * d.y) + s.conic.y * d.x * d.y;
    if power < 0.0 || power > 4.5 { discard; }
    let alpha = min(s.opacity * exp(-power), 0.99);
    if alpha < 1.0 / 255.0 { discard; }
    return vec4f(s.colour * alpha, alpha);
}
