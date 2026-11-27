// Domain colouring (splinx_math::domain) on the GPU, in two passes: `values` evaluates f at every pixel and one pixel
// round them, `colour` colours each pixel from its value and its neighbours' (the modulus lines' width needs
// |∇ ln|f||), as `colour` and `pixel` do on the CPU. The functions (`f0`, `f1`, … and `fk`) are written in from the
// compiled programs at `// FUNCTIONS`; the complex functions they call at `// PRELUDE`.

struct U {
    x0: f32,
    y1: f32,
    du: f32,
    ppt: f32,
    w: u32,
    h: u32,
    stage: u32,
    mix: f32,
    ln_base: f32,
    phase_n: f32,
    line_width: f32,
    strength: f32,
    brightness: f32,
    modulus: u32,
    pad0: u32,
    pad1: u32,
    bg: vec4<f32>,
}

@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var<storage, read> P: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read> lut: array<vec4<f32>>;
@group(0) @binding(3) var<storage, read_write> vals: array<vec2<f32>>;
@group(0) @binding(4) var<storage, read_write> outp: array<u32>;

// PRELUDE

// FUNCTIONS

fn value(z: vec2<f32>) -> vec2<f32> {
    let a = fk(u.stage, z);
    if (u.mix <= 0.0) {
        return a;
    }
    let b = fk(u.stage + 1u, z);
    if (u.mix >= 1.0) {
        return b;
    }
    return a * (1.0 - u.mix) + b * u.mix;
}

@compute @workgroup_size(8, 8)
fn values(@builtin(global_invocation_id) id: vec3<u32>) {
    let row = u.w + 2u;
    if (id.x >= row || id.y >= u.h + 2u) {
        return;
    }
    let z = vec2<f32>(u.x0 + (f32(id.x) - 0.5) * u.du, u.y1 - (f32(id.y) - 0.5) * u.du);
    vals[id.y * row + id.x] = value(z);
}

fn bad(w: vec2<f32>) -> bool {
    return !(abs(w.x) < 1.0e37 && abs(w.y) < 1.0e37);
}

fn ln_abs(i: u32, j: u32) -> f32 {
    let w = vals[j * (u.w + 2u) + i];
    if (bad(w)) {
        return 0.0;
    }
    let r = length(w);
    if (!(r > 0.0) || r > 1.0e37) {
        return 0.0;
    }
    return log(r);
}

fn coverage(d: f32, gl0: f32) -> f32 {
    let gl = max(gl0, 1.0e-12);
    let px = d / gl;
    let cov = clamp(0.5 * u.line_width * u.ppt + 0.5 - px, 0.0, 1.0);
    let spacing = 1.0 / gl / u.ppt;
    let fade = clamp((spacing - 2.5) / 3.0, 0.0, 1.0);
    return cov * fade;
}

@compute @workgroup_size(8, 8)
fn colour(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= u.w || id.y >= u.h) {
        return;
    }
    let i = id.x + 1u;
    let j = id.y + 1u;
    let w = vals[j * (u.w + 2u) + i];
    var rgb = u.bg.xyz;
    if (!bad(w)) {
        let ph = atan2(w.y, w.x);
        let k = min(u32(fract(ph / (2.0 * 3.14159265358979)) * 256.0), 255u);
        rgb = lut[k].xyz * u.brightness;
        let l = ln_abs(i, j);
        let gx = 0.5 * (ln_abs(i + 1u, j) - ln_abs(i - 1u, j));
        let gy = 0.5 * (ln_abs(i, j + 1u) - ln_abs(i, j - 1u));
        let g = length(vec2<f32>(gx, gy));
        if (u.modulus == 0u || u.phase_n > 0.0) {
            var dark = 0.0;
            if (u.modulus == 0u) {
                let q = l / u.ln_base;
                dark = max(dark, coverage(abs(q - round(q)), g / u.ln_base));
            }
            if (u.phase_n > 0.0) {
                let n = u.phase_n / (2.0 * 3.14159265358979);
                let q = ph * n;
                dark = max(dark, coverage(abs(q - round(q)), g * n));
            }
            let a = u.strength * dark;
            rgb = rgb * (1.0 - a) + u.bg.xyz * a;
        } else if (u.modulus == 1u) {
            let q = l / u.ln_base;
            rgb = rgb * (0.72 + 0.28 * (q - floor(q)));
        }
    }
    let c = vec3<u32>(clamp(rgb + vec3<f32>(0.5), vec3<f32>(0.0), vec3<f32>(255.0)));
    outp[id.y * u.w + id.x] = c.x | (c.y << 8u) | (c.z << 16u) | (255u << 24u);
}
