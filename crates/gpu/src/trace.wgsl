// The path tracer of splinx-three (crates/three/src/trace/integrator.rs) on the GPU, step for step, in single
// precision: one thread per pixel, `dims.w` samples each, their sums written out (the host adds them to the film).
// The arrays are laid out by splinx_three::trace::flat.

struct Tri { v0: vec3f, id: u32, e1: vec3f, p1: f32, e2: vec3f, p2: f32 }
struct Shade { n0: vec3f, solid: u32, n1: vec3f, has_rgb: u32, n2: vec3f, p0: f32, ng: vec3f, p1: f32,
               c0: vec3f, p2: f32, c1: vec3f, p3: f32, c2: vec3f, p4: f32 }
struct Look { base: vec3f, kind: u32, absorb: vec3f, coat: f32, emit: vec3f, alpha: f32,
              frost: f32, ior: f32, prio: u32, clear: u32 }
struct Emitter { c0: vec3f, solid: u32, c1: vec3f, cdf: f32, c2: vec3f, p: f32 }
struct Sun { dir: vec3f, cos_max: f32, irr: vec3f, p: f32 }
struct Params {
    m0: vec4f, m1: vec4f, m2: vec4f, center: vec4f, region: vec4f, lens: vec4f, scene: vec4f, env: vec4f,
    dims: vec4u, flags: vec4u, counts: vec4u,
    // fog (flags.z bit 16): σₜ, g, smoke shape (0 uniform, 1 wisps, 2 plume, 3 layers), smoke cover; its albedo, smoke
    // scale; its box's low corner, smoke detail; its high corner, smoke time
    fog: vec4f, fog_albedo: vec4f, fog_lo: vec4f, fog_hi: vec4f,
}
struct Px { light: vec4f, albedo: vec3f, depth: f32, normal: vec3f, hits: f32 }

@group(0) @binding(1) var<storage, read> tris: array<Tri>;
@group(0) @binding(2) var<storage, read> shades: array<Shade>;
@group(0) @binding(3) var<storage, read> looks: array<Look>;
@group(0) @binding(4) var<storage, read> emitters: array<Emitter>;
@group(0) @binding(5) var<storage, read> suns: array<Sun>;
@group(0) @binding(6) var<storage, read> env_px: array<vec4f>;
@group(0) @binding(7) var<storage, read> env_rows: array<f32>;
@group(0) @binding(8) var<storage, read> env_cols: array<f32>;
@group(0) @binding(9) var<uniform> P: Params;
@group(0) @binding(10) var<storage, read_write> sums: array<Px>;

const PI: f32 = 3.14159265358979;
const NONE: u32 = 0xffffffffu;
const BOUNCED_MAX: f32 = 1.5;
const LENS_DIM: u32 = 0x4c454e53u;

// ---- the sampler: R2 shifted per pixel and dimension by a hash (as sampler.rs, with 32-bit hashes) ----

fn hash(x: u32) -> u32 {
    var v = x;
    v ^= v >> 16u; v *= 0x7feb352du; v ^= v >> 15u; v *= 0x846ca68bu; v ^= v >> 16u;
    return v;
}
fn u01(h: u32) -> f32 { return f32(h >> 8u) * (1.0 / 16777216.0); }

struct Smp { pixel: u32, index: u32 }

fn pair(s: Smp, dim: u32) -> vec2f {
    let h = hash(s.pixel ^ hash(dim + 0x9e3779b9u));
    // R2 in fixed point: the plastic constant's powers × 2³², exact however many samples
    return vec2f(u01(h + 3242174889u * s.index), u01(hash(h) + 2447445413u * s.index));
}
fn rnd(s: Smp, dim: u32) -> vec2f {
    let h = hash(s.pixel ^ hash((s.index * 0x9e3779b1u) ^ (dim + 0x632be59bu)));
    return vec2f(u01(h), u01(hash(h)));
}
fn halton(s: Smp, salt: u32) -> vec2f {
    let h = hash(s.pixel ^ hash(salt + 0x4f6cdd1du));
    let n = s.index + 1u;
    let b2 = f32(reverseBits(n) >> 8u) * (1.0 / 16777216.0);
    var b3 = 0.0; var f = 1.0 / 3.0; var k = n;
    loop { if k == 0u { break; } b3 += f32(k % 3u) * f; k /= 3u; f /= 3.0; }
    return fract(vec2f(b2 + u01(h), b3 + u01(hash(h))));
}

// ---- small maths ----

fn lum(c: vec3f) -> f32 { return dot(c, vec3f(0.2126, 0.7152, 0.0722)); }
fn maxc(c: vec3f) -> f32 { return max(c.x, max(c.y, c.z)); }
fn minc(c: vec3f) -> f32 { return min(c.x, min(c.y, c.z)); }

// an orthonormal frame round unit n (Duff et al. 2017)
fn to_world(l: vec3f, n: vec3f) -> vec3f {
    let s = select(-1.0, 1.0, n.z >= 0.0);
    let a = -1.0 / (s + n.z);
    let b = n.x * n.y * a;
    let t = vec3f(1.0 + s * n.x * n.x * a, s * b, -s * n.x);
    let bt = vec3f(b, s + n.y * n.y * a, -n.y);
    return t * l.x + bt * l.y + n * l.z;
}
fn basis_t(n: vec3f) -> vec3f {
    let s = select(-1.0, 1.0, n.z >= 0.0);
    let a = -1.0 / (s + n.z);
    return vec3f(1.0 + s * n.x * n.x * a, s * n.x * n.y * a, -s * n.x);
}
fn basis_b(n: vec3f) -> vec3f {
    let s = select(-1.0, 1.0, n.z >= 0.0);
    let a = -1.0 / (s + n.z);
    return vec3f(n.x * n.y * a, s + n.y * n.y * a, -n.y);
}

fn clamp_bounced(c: vec3f, rough: bool) -> vec3f {
    let m = maxc(c);
    if !rough || m <= BOUNCED_MAX { return c; }
    return c * (BOUNCED_MAX / m);
}

fn view_to_scene(v: vec3f) -> vec3f { return P.m0.xyz * v.x + P.m1.xyz * v.y + P.m2.xyz * v.z; }
fn scene_to_view(v: vec3f) -> vec3f { return vec3f(dot(P.m0.xyz, v), dot(P.m1.xyz, v), dot(P.m2.xyz, v)); }

// ---- rays and the hierarchy ----

struct Hit { t: f32, id: u32, u: f32, v: f32 }

// WALK

struct Surf { p: vec3f, ng: vec3f, ns: vec3f, front: bool, solid: u32, base: vec3f }

fn surface(o: vec3f, d: vec3f, h: Hit) -> Surf {
    let s = shades[h.id];
    let w = vec3f(1.0 - h.u - h.v, h.u, h.v);
    var ns = w.x * s.n0 + w.y * s.n1 + w.z * s.n2;
    ns = select(s.ng, normalize(ns), dot(ns, ns) > 1e-20);
    let front = dot(d, s.ng) < 0.0;
    let f = select(-1.0, 1.0, front);
    let ng = s.ng * f;
    ns = ns * f;
    if dot(ns, ng) <= 0.0 { ns = ng; }
    var base = looks[s.solid].base;
    if s.has_rgb != 0u { base = w.x * s.c0 + w.y * s.c1 + w.z * s.c2; }
    return Surf(o + d * h.t, ng, ns, front, s.solid, base);
}

// ---- nested see-through bodies (media.rs), at most four deep ----

struct Media { s: array<u32, 4>, p: array<u32, 4>, n: u32 }

fn m_top(m: Media) -> u32 {
    var best = NONE; var bp = 0u;
    for (var i = 0u; i < m.n; i++) { if best == NONE || m.p[i] >= bp { best = m.s[i]; bp = m.p[i]; } }
    return best;
}
fn m_top_p(m: Media) -> u32 {
    var bp = 0u;
    for (var i = 0u; i < m.n; i++) { bp = max(bp, m.p[i]); }
    return bp;
}
fn m_contains(m: Media, s: u32) -> bool {
    for (var i = 0u; i < m.n; i++) { if m.s[i] == s { return true; } }
    return false;
}
fn m_enter(m: Media, s: u32, p: u32) -> Media {
    var r = m;
    if r.n < 4u && !m_contains(r, s) { r.s[r.n] = s; r.p[r.n] = p; r.n += 1u; }
    return r;
}
fn m_leave(m: Media, s: u32) -> Media {
    var r = Media(array<u32, 4>(0u, 0u, 0u, 0u), array<u32, 4>(0u, 0u, 0u, 0u), 0u);
    for (var i = 0u; i < m.n; i++) { if m.s[i] != s { r.s[r.n] = m.s[i]; r.p[r.n] = m.p[i]; r.n += 1u; } }
    return r;
}
fn m_is_interface(m: Media, s: u32, p: u32, entering: bool) -> bool {
    if entering { return m_top_p(m) <= p; }
    for (var i = 0u; i < m.n; i++) { if m.s[i] != s && m.p[i] > p { return false; } }
    return true;
}
fn m_beyond(m: Media, s: u32, p: u32, entering: bool) -> u32 {
    if entering { return m_top(m_enter(m, s, p)); }
    return m_top(m_leave(m, s));
}

// What of the light the solids let along the ray from tmin to tmax (scene.rs `transmittance`).
fn solids_pass(o: vec3f, d: vec3f, tmin: f32, tmax: f32) -> vec3f {
    if (P.flags.z & 8u) == 0u {
        return select(vec3f(1.0), vec3f(0.0), walk(o, d, tmin, tmax, 1u).hit.id != NONE);
    }
    return walk(o, d, tmin, tmax, 2u).through;
}

// ... and the fog too (integrator.rs: the solids' transmittance × `fogged`).
fn transmittance(o: vec3f, d: vec3f, tmin: f32, tmax: f32) -> vec3f {
    return solids_pass(o, d, tmin, tmax) * fog_pass(o, d, tmin, tmax);
}

// ---- fog (fog.rs): uniform in a box, Henyey–Greenstein scattering ----

fn has_fog() -> bool { return (P.flags.z & 16u) != 0u; }

// The part of the ray inside the fog's box between tmin and tmax: (t0, t1), t1 <= t0 when none.
fn fog_span(o: vec3f, d: vec3f, tmin: f32, tmax: f32) -> vec2f {
    var t0 = tmin; var t1 = tmax;
    for (var k = 0; k < 3; k++) {
        if abs(d[k]) < 1e-30 {
            if o[k] < P.fog_lo[k] || o[k] > P.fog_hi[k] { return vec2f(1.0, 0.0); }
            continue;
        }
        let a = (P.fog_lo[k] - o[k]) / d[k];
        let b = (P.fog_hi[k] - o[k]) / d[k];
        t0 = max(t0, min(a, b));
        t1 = min(t1, max(a, b));
    }
    return vec2f(t0, t1);
}
// ---- smoke (fog.rs `Smoke`): the density as fractal value noise in the box, the same integer hash as the CPU's ----

fn has_smoke() -> bool { return P.fog.z > 0.5; }

fn lattice(x: i32, y: i32, z: i32) -> f32 {
    var h = (bitcast<u32>(x) * 0x8da6b343u) ^ (bitcast<u32>(y) * 0xd8163841u) ^ (bitcast<u32>(z) * 0xcb1ab31fu);
    h ^= h >> 16u; h *= 0x7feb352du; h ^= h >> 15u; h *= 0x846ca68bu; h ^= h >> 16u;
    return f32(h >> 8u) / 16777216.0;
}

fn value_noise(q: vec3f) -> f32 {
    let f = floor(q);
    let i = vec3i(f);
    let t = q - f;
    let w = t * t * (3.0 - 2.0 * t);
    let x00 = mix(lattice(i.x, i.y, i.z), lattice(i.x + 1, i.y, i.z), w.x);
    let x10 = mix(lattice(i.x, i.y + 1, i.z), lattice(i.x + 1, i.y + 1, i.z), w.x);
    let x01 = mix(lattice(i.x, i.y, i.z + 1), lattice(i.x + 1, i.y, i.z + 1), w.x);
    let x11 = mix(lattice(i.x, i.y + 1, i.z + 1), lattice(i.x + 1, i.y + 1, i.z + 1), w.x);
    return mix(mix(x00, x10, w.y), mix(x01, x11, w.y), w.z);
}

fn step01(a: f32, b: f32, x: f32) -> f32 {
    let t = clamp((x - a) / (b - a), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

fn density(p: vec3f) -> f32 {
    if !has_smoke() { return 1.0; }
    let size = max(P.fog_hi.xyz - P.fog_lo.xyz, vec3f(1e-9));
    let side = max(size.x, max(size.y, size.z));
    let u = (p - P.fog_lo.xyz) / size;
    let f = 1.0 / (clamp(P.fog_albedo.w, 0.02, 2.0) * side);
    let q = (p - P.fog_lo.xyz) * f + vec3f(0.2, 0.45, 0.15) * P.fog_hi.w;
    var n = 0.0; var amp = 1.0; var freq = 1.0; var norm = 0.0;
    let octaves = u32(clamp(P.fog_lo.w, 1.0, 6.0));
    for (var k = 0u; k < octaves; k++) {
        n += amp * value_noise(q * freq);
        norm += amp; amp *= 0.5; freq *= 2.03;
    }
    n /= norm;
    let cover = clamp(P.fog.w, 0.0, 1.0);
    let c = 1.0 - cover;
    let h = 1.0 - u.y;
    var dd = 0.0;
    let shape = u32(P.fog.z + 0.5);
    if shape == 1u {
        dd = step01(c * 0.8 + 0.05, c * 0.8 + 0.35, n);
    } else if shape == 2u {
        let r = (0.05 + 0.3 * h) * (0.5 + cover);
        let dist = length(vec2f(u.x - 0.5, u.z - 0.5)) + (n - 0.5) * 0.6 * (0.3 + h);
        dd = step01(r, r * 0.3, dist) * step01(0.0, 0.06, h) * (1.0 - step01(0.7, 1.0, h)) * step01(0.3, 0.7, n);
    } else {
        dd = step01(c * 0.6, c * 0.6 + 0.3, n) * (1.0 - step01(0.05, 0.15 + 0.45 * cover, h));
    }
    // thinning out towards the box's sides and top (not its floor)
    let edge = step01(0.0, 0.15, min(u.x, 1.0 - u.x)) * step01(0.0, 0.15, min(u.z, 1.0 - u.z)) * step01(0.0, 0.15, u.y);
    return clamp(dd * edge, 0.0, 1.0);
}

fn sigma_at(p: vec3f) -> f32 { return P.fog.x * density(p); }

fn ray_jitter(o: vec3f) -> f32 { return fract(sin(dot(o, vec3f(12.9898, 78.233, 37.719))) * 43758.5453); }

// The march across (a, b): step length, steps, first sample.
fn march(o: vec3f, a: f32, b: f32) -> vec3f {
    let size = P.fog_hi.xyz - P.fog_lo.xyz;
    let side = max(max(size.x, max(size.y, size.z)), 1e-9);
    let n = min(max(ceil((b - a) / (side / 128.0)), 1.0), 512.0);
    let dt = (b - a) / n;
    return vec3f(dt, n, a + ray_jitter(o) * dt);
}

fn fog_pass(o: vec3f, d: vec3f, tmin: f32, tmax: f32) -> f32 {
    if !has_fog() { return 1.0; }
    let sp = fog_span(o, d, tmin, tmax);
    if sp.y <= sp.x { return 1.0; }
    if !has_smoke() { return exp(-P.fog.x * (sp.y - sp.x)); }
    let m = march(o, sp.x, sp.y);
    var tau = 0.0;
    for (var i = 0u; i < u32(m.y); i++) { tau += density(o + d * (m.z + f32(i) * m.x)); }
    return exp(-tau * m.x * P.fog.x);
}

// Where along (a, b) the optical depth reaches −ln(1 − ξ): a flight's end (below 0: none, it crosses).
fn fog_flight(o: vec3f, d: vec3f, a: f32, b: f32, xi: f32) -> f32 {
    let depth = -log(max(1.0 - xi, 1e-30)) / max(P.fog.x, 1e-30);
    if !has_smoke() { return select(-1.0, a + depth, a + depth < b); }
    let m = march(o, a, b);
    var acc = 0.0;
    for (var i = 0u; i < u32(m.y); i++) {
        let rho = density(o + d * (m.z + f32(i) * m.x));
        if acc + rho * m.x >= depth { return min(a + f32(i) * m.x + (depth - acc) / max(rho, 1e-12), b); }
        acc += rho * m.x;
    }
    return -1.0;
}
fn phase(c: f32) -> f32 {
    let g = clamp(P.fog.y, -0.95, 0.95);
    let dd = 1.0 + g * g - 2.0 * g * c;
    return (1.0 - g * g) / (4.0 * PI * dd * max(sqrt(dd), 1e-12));
}
fn sample_phase(d: vec3f, u: f32, v: f32) -> vec3f {
    let g = clamp(P.fog.y, -0.95, 0.95);
    var c = 1.0 - 2.0 * u;
    if abs(g) >= 1e-3 {
        let sq = (1.0 - g * g) / (1.0 - g + 2.0 * g * u);
        c = clamp((1.0 + g * g - sq * sq) / (2.0 * g), -1.0, 1.0);
    }
    let sn = sqrt(max(1.0 - c * c, 0.0));
    let phi = 2.0 * PI * v;
    return to_world(vec3f(sn * cos(phi), sn * sin(phi), c), d);
}

// ---- the surroundings (light.rs `sky`, environment.rs) ----

fn env_point(d: vec3f) -> vec2f {
    let theta = acos(clamp(-d.y, -1.0, 1.0));
    let phi = atan2(d.x, d.z) + P.env.z;
    let u = phi / (2.0 * PI);
    return vec2f(u - floor(u), theta / PI);
}
fn env_pixel(uv: vec2f) -> u32 {
    let w = u32(P.env.x); let h = u32(P.env.y);
    let x = min(u32(uv.x * P.env.x), w - 1u);
    let y = min(u32(uv.y * P.env.y), h - 1u);
    return y * w + x;
}
fn env_radiance(d: vec3f) -> vec3f { return env_px[env_pixel(env_point(d))].xyz * P.env.w; }
fn env_pdf_view(d: vec3f) -> f32 {
    let uv = env_point(d);
    let i = env_pixel(uv);
    let w = u32(P.env.x);
    var start = 0.0;
    if i % w != 0u { start = env_cols[i - 1u]; }
    let weight = env_cols[i] - start;
    let s = max(sin(uv.y * PI), 1e-6);
    return weight / P.scene.w * (P.env.x * P.env.y) / (2.0 * PI * PI * s);
}
fn env_pdf(d: vec3f) -> f32 { return env_pdf_view(normalize(scene_to_view(d))); }

struct EnvS { dir: vec3f, rad: vec3f, pdf: f32 }

fn env_sample(a: f32, b: f32) -> EnvS {
    let w = u32(P.env.x); let h = u32(P.env.y);
    let total = P.scene.w;
    // the first row whose running total reaches a × total, and in it the first pixel reaching b × its total
    var lo = 0u; var hi = h;
    loop { if lo >= hi { break; } let mid = (lo + hi) / 2u; if env_rows[mid] < a * total { lo = mid + 1u; } else { hi = mid; } }
    let y = min(lo, h - 1u);
    let row0 = y * w;
    let row_total = env_cols[row0 + w - 1u];
    lo = 0u; hi = w;
    loop { if lo >= hi { break; } let mid = (lo + hi) / 2u; if env_cols[row0 + mid] < b * row_total { lo = mid + 1u; } else { hi = mid; } }
    let x = min(lo, w - 1u);
    var lo_y = 0.0; if y > 0u { lo_y = env_rows[y - 1u]; }
    let fy = clamp((a * total - lo_y) / max(env_rows[y] - lo_y, 1e-30), 0.0, 1.0);
    var lo_x = 0.0; if x > 0u { lo_x = env_cols[row0 + x - 1u]; }
    let fx = clamp((b * row_total - lo_x) / max(env_cols[row0 + x] - lo_x, 1e-30), 0.0, 1.0);
    let u = (f32(x) + fx) / P.env.x;
    let v = (f32(y) + fy) / P.env.y;
    let theta = v * PI;
    let phi = u * 2.0 * PI - P.env.z;
    let dv = vec3f(sin(theta) * sin(phi), -cos(theta), sin(theta) * cos(phi));
    return EnvS(view_to_scene(dv), env_radiance(dv), env_pdf_view(dv));
}

fn has_env() -> bool { return (P.flags.z & 4u) != 0u; }

fn panel(az: f32, el: f32, a0: f32, a1: f32, e0: f32, e1: f32) -> f32 {
    let ex = clamp(min(az - a0, a1 - az) / 3.0, 0.0, 1.0);
    let ey = clamp(min(el - e0, e1 - el) / 3.0, 0.0, 1.0);
    return ex * ey;
}

fn sky(d: vec3f) -> vec3f {
    let v = scene_to_view(d);
    if has_env() { return env_radiance(normalize(v)); }
    let up = -v.y;
    var c: vec3f;
    if up >= 0.0 { c = mix(vec3f(0.86, 0.87, 0.9), vec3f(1.0), pow(up, 0.6)); }
    else { c = mix(vec3f(0.86, 0.87, 0.9), vec3f(0.32, 0.32, 0.34), pow(-up, 0.5)); }
    c *= P.lens.w;
    if (P.flags.z & 2u) == 0u { return c; }
    let az = degrees(atan2(v.x, v.z));
    let el = degrees(asin(clamp(-v.y, -1.0, 1.0)));
    let glow = 2.4 * panel(az, el, -75.0, -25.0, 20.0, 60.0) + 1.8 * panel(az, el, 55.0, 70.0, -10.0, 45.0);
    return c + vec3f(glow);
}

fn toward(s: Sun, u: f32, v: f32) -> vec3f {
    let c = 1.0 - u * (1.0 - s.cos_max);
    let sn = sqrt(max(1.0 - c * c, 0.0));
    let phi = 2.0 * PI * v;
    let d = to_world(vec3f(sn * cos(phi), sn * sin(phi), c), s.dir);
    return select(s.dir, d, dot(d, s.dir) > 0.0);
}

// ---- glowing solids (scene.rs `Emitters`) ----

struct LightPt { p: vec3f, n: vec3f, rad: vec3f, pdf_area: f32, ok: bool }

fn emit_sample(s: f32, u: f32, v: f32) -> LightPt {
    let n_e = P.counts.x;
    let total = P.scene.z;
    var lo = 0u; var hi = n_e;
    loop { if lo >= hi { break; } let mid = (lo + hi) / 2u; if emitters[mid].cdf < s * total { lo = mid + 1u; } else { hi = mid; } }
    let e = emitters[min(lo, n_e - 1u)];
    let r = sqrt(u);
    let a = 1.0 - r;
    let b = r * (1.0 - v);
    let p = a * e.c0 + b * e.c1 + (1.0 - a - b) * e.c2;
    let c = cross(e.c1 - e.c0, e.c2 - e.c0);
    let look = looks[e.solid];
    return LightPt(p, normalize(c), look.emit, lum(look.emit) / total, dot(c, c) > 0.0);
}
fn emit_pdf_area(solid: u32) -> f32 { return lum(looks[solid].emit) / P.scene.z; }

// ---- surfaces (bsdf.rs) ----

struct Bsdf { kind: u32, base: vec3f, coat: f32, alpha: f32 }
struct Smpl { wi: vec3f, w: vec3f, ok: bool }

fn is_metal(b: Bsdf) -> bool { return b.kind == 2u; }

fn fresnel(b: Bsdf, c: f32) -> vec3f {
    let f0 = select(vec3f(0.04), b.base, is_metal(b));
    return f0 + (1.0 - f0) * pow(1.0 - clamp(c, 0.0, 1.0), 5.0);
}
fn g1(a2: f32, c0: f32) -> f32 {
    let c = clamp(c0, 1e-6, 1.0);
    return 2.0 * c / (c + sqrt(a2 + (1.0 - a2) * c * c));
}
fn ggx(b: Bsdf, n: vec3f, wo: vec3f, wi: vec3f, h: vec3f) -> f32 {
    let a2 = b.alpha * b.alpha;
    let nh = max(dot(n, h), 0.0);
    let q = nh * nh * (a2 - 1.0) + 1.0;
    let d = a2 / max(PI * q * q, 1e-30);
    return d * g1(a2, dot(n, wo)) * g1(a2, dot(n, wi));
}
fn b_eval(b: Bsdf, n: vec3f, wo: vec3f, wi: vec3f) -> vec3f {
    let no = dot(n, wo); let ni = dot(n, wi);
    if no <= 0.0 || ni <= 0.0 { return vec3f(0.0); }
    let hh = wo + wi;
    if dot(hh, hh) < 1e-20 { return vec3f(0.0); }
    let h = normalize(hh);
    let f = fresnel(b, dot(wo, h));
    let spec = ggx(b, n, wo, wi, h) / max(4.0 * no * ni, 1e-12);
    if is_metal(b) { return f * spec * ni; }
    return ((b.base / PI) * (1.0 - b.coat * f) + b.coat * f * spec) * ni;
}
fn spec_chance(b: Bsdf) -> f32 { return select(clamp(b.coat * 0.5, 0.0, 0.9), 1.0, is_metal(b)); }
fn b_pdf(b: Bsdf, n: vec3f, wo: vec3f, wi: vec3f) -> f32 {
    let ni = dot(n, wi);
    if ni <= 0.0 || dot(n, wo) <= 0.0 { return 0.0; }
    var sp = 0.0;
    let hh = wo + wi;
    if dot(hh, hh) > 1e-20 {
        let h = normalize(hh);
        let a2 = b.alpha * b.alpha;
        let nh = max(dot(n, h), 0.0);
        let q = nh * nh * (a2 - 1.0) + 1.0;
        let d = a2 / max(PI * q * q, 1e-30);
        sp = d * nh / max(4.0 * abs(dot(wo, h)), 1e-12);
    }
    let p = spec_chance(b);
    return p * sp + (1.0 - p) * ni / PI;
}
fn b_sample(b: Bsdf, n: vec3f, wo: vec3f, s: f32, u: f32, v: f32) -> Smpl {
    var r = Smpl(vec3f(0.0), vec3f(0.0), false);
    if dot(n, wo) <= 0.0 { return r; }
    var wi: vec3f;
    if s < spec_chance(b) {
        let a2 = b.alpha * b.alpha;
        let c = sqrt(max((1.0 - u) / (1.0 + (a2 - 1.0) * u), 0.0));
        let sn = sqrt(max(1.0 - c * c, 0.0));
        let phi = 2.0 * PI * v;
        let h = to_world(vec3f(sn * cos(phi), sn * sin(phi), c), n);
        wi = -wo + h * (2.0 * dot(wo, h));
    } else {
        let rr = sqrt(u);
        let phi = 2.0 * PI * v;
        wi = to_world(vec3f(rr * cos(phi), rr * sin(phi), sqrt(max(1.0 - u, 0.0))), n);
    }
    let pdf = b_pdf(b, n, wo, wi);
    if pdf <= 1e-12 { return r; }
    return Smpl(wi, b_eval(b, n, wo, wi) / pdf, true);
}

fn smooth_interface(n: vec3f, wo: vec3f, eta: f32, s: f32) -> Smpl {
    let ci = clamp(dot(n, wo), 0.0, 1.0);
    let s2 = eta * eta * (1.0 - ci * ci);
    let refl = -wo + n * (2.0 * ci);
    if s2 >= 1.0 { return Smpl(refl, vec3f(1.0), true); }
    let ct = sqrt(1.0 - s2);
    let rs = (eta * ci - ct) / (eta * ci + ct);
    let rp = (ci - eta * ct) / (ci + eta * ct);
    if s < 0.5 * (rs * rs + rp * rp) { return Smpl(refl, vec3f(1.0), true); }
    let t = -wo * eta + n * (eta * ci - ct);
    return Smpl(normalize(t), vec3f(1.0), dot(t, t) > 1e-20);
}

fn visible_normal(n: vec3f, wo: vec3f, alpha: f32, u: f32, v: f32) -> vec4f {
    let t = basis_t(n); let b = basis_b(n);
    let ve = vec3f(dot(wo, t), dot(wo, b), dot(wo, n));
    if ve.z <= 0.0 { return vec4f(0.0); }
    let vh = normalize(vec3f(alpha * ve.x, alpha * ve.y, ve.z));
    let len2 = vh.x * vh.x + vh.y * vh.y;
    var t1 = vec3f(1.0, 0.0, 0.0);
    if len2 > 1e-12 { t1 = vec3f(-vh.y, vh.x, 0.0) / sqrt(len2); }
    let t2 = cross(vh, t1);
    let r = sqrt(u);
    let phi = 2.0 * PI * v;
    let p1 = r * cos(phi);
    let k = 0.5 * (1.0 + vh.z);
    let p2 = (1.0 - k) * sqrt(max(1.0 - p1 * p1, 0.0)) + k * r * sin(phi);
    let up = sqrt(max(1.0 - p1 * p1 - p2 * p2, 0.0));
    let nh = t1 * p1 + t2 * p2 + vh * up;
    let l = normalize(vec3f(alpha * nh.x, alpha * nh.y, max(nh.z, 1e-6)));
    return vec4f(to_world(l, n), 1.0);
}

fn rough_interface(n: vec3f, wo: vec3f, eta: f32, alpha: f32, s0: f32, u0: f32, v0: f32) -> Smpl {
    let a2 = alpha * alpha;
    for (var k = 0; k < 8; k++) {
        let kf = f32(k);
        let s = fract(s0 + kf * 0.61803398875);
        let u = fract(u0 + kf * 0.75487766625);
        let v = fract(v0 + kf * 0.56984029099);
        let mm = visible_normal(n, wo, alpha, u, v);
        if mm.w == 0.0 { continue; }
        let m = mm.xyz;
        let ci = dot(wo, m);
        if ci <= 0.0 { continue; }
        let s2 = eta * eta * (1.0 - ci * ci);
        let refl = -wo + m * (2.0 * ci);
        var f = 1.0;
        if s2 < 1.0 {
            let ct = sqrt(1.0 - s2);
            let rs = (eta * ci - ct) / (eta * ci + ct);
            let rp = (ci - eta * ct) / (ci + eta * ct);
            f = 0.5 * (rs * rs + rp * rp);
        }
        var wi: vec3f;
        if s < f {
            if dot(refl, n) <= 0.0 { continue; }
            wi = refl;
        } else {
            let ct = sqrt(1.0 - s2);
            let t = normalize(-wo * eta + m * (eta * ci - ct));
            if dot(t, n) >= 0.0 { continue; }
            wi = t;
        }
        let c = clamp(abs(dot(wi, n)), 1e-6, 1.0);
        let g = 2.0 * c / (c + sqrt(a2 + (1.0 - a2) * c * c));
        return Smpl(wi, vec3f(g), true);
    }
    return Smpl(vec3f(0.0), vec3f(0.0), false);
}

// ---- the camera (view.rs) ----

fn lens_point(blades: u32, u: f32, v: f32) -> vec2f {
    if blades < 3u {
        let r = sqrt(u); let phi = 2.0 * PI * v;
        return vec2f(r * cos(phi), r * sin(phi));
    }
    let n = f32(blades);
    let k = min(floor(u * n), n - 1.0);
    let w = u * n - k;
    let a0 = 2.0 * PI * k / n; let a1 = 2.0 * PI * (k + 1.0) / n;
    let s = sqrt(w);
    let b = s * (1.0 - v); let c = s * v;
    return vec2f(b * cos(a0) + c * cos(a1), b * sin(a0) + c * sin(a1));
}

struct Ray { o: vec3f, d: vec3f }

fn camera_ray(x: f32, y: f32, lens: vec2f) -> Ray {
    let c = P.center.xyz;
    var q: vec3f; var d: vec3f;
    if (P.flags.z & 1u) != 0u {
        let e = P.center.w;
        q = vec3f(0.0, 0.0, e);
        d = normalize(vec3f(x - c.x, y - c.y, -e));
    } else {
        q = vec3f(x - c.x, y - c.y, P.region.w);
        d = vec3f(0.0, 0.0, -1.0);
    }
    if P.lens.x > 0.0 && d.z < -1e-9 {
        let t = (P.lens.y - q.z) / d.z;
        let f = q + d * t;
        let r = 0.5 * P.lens.x * abs(q.z - P.lens.y) / max(0.5 * P.region.w, 1e-9);
        let lp = lens_point(u32(P.lens.z), lens.x, lens.y);
        q = vec3f(q.x + r * lp.x, q.y + r * lp.y, q.z);
        d = normalize(f - q);
    }
    return Ray(c + view_to_scene(q), view_to_scene(d));
}

// ---- the lights at a point (integrator.rs `direct`), for an opaque surface ----

// The scattering at a point towards the path: the surface's BSDF × cosine, or in fog (`fd`: the way the path came)
// the phase function; and the density it chooses a direction with.
fn scat_eval(b: Bsdf, ns: vec3f, wo: vec3f, wi: vec3f, fog: bool, fd: vec3f) -> vec3f {
    if fog { return vec3f(phase(dot(wi, fd))); }
    return b_eval(b, ns, wo, wi);
}
fn scat_pdf(b: Bsdf, ns: vec3f, wo: vec3f, wi: vec3f, fog: bool, fd: vec3f) -> f32 {
    if fog { return phase(dot(wi, fd)); }
    return b_pdf(b, ns, wo, wi);
}

// `fog`: a point in the fog (light from all round, no glowing solids: the equiangular estimate counts those)
fn direct(o: vec3f, ng: vec3f, b: Bsdf, ns: vec3f, wo: vec3f, thr: vec3f, rough: bool, s: Smp, dim: ptr<function, u32>,
          fog: bool, fd: vec3f) -> vec3f {
    let eps = P.scene.x; let far = P.scene.y;
    var light = vec3f(0.0);
    // each light in turn (the suns, the environment, a point of the glowing solids): a direction, the light it
    // brings (already weighed), how far the shadow ray goes; then one shadow ray each, all from this one place
    let n_suns = P.flags.w;
    for (var i = 0u; i < n_suns + 2u; i++) {
        var wi = vec3f(0.0);
        var e = vec3f(0.0);
        var reach = far;
        if i < n_suns {
            let sun = suns[i];
            let uv = pair(s, *dim); *dim += 1u;
            wi = toward(sun, uv.x, uv.y);
            if !fog && dot(ng, wi) <= 0.0 { continue; }
            e = scat_eval(b, ns, wo, wi, fog, fd) * sun.irr;
        } else if i == n_suns {
            if !has_env() { continue; }
            let ab = pair(s, *dim); *dim += 1u;
            let en = env_sample(ab.x, ab.y);
            wi = en.dir;
            if en.pdf <= 0.0 || (!fog && dot(ng, wi) <= 0.0) { continue; }
            let pb = scat_pdf(b, ns, wo, wi, fog, fd);
            e = scat_eval(b, ns, wo, wi, fog, fd) * en.rad * (en.pdf / max(en.pdf * en.pdf + pb * pb, 1e-30));
        } else {
            if P.counts.x == 0u || fog { continue; }
            let pk = pair(s, *dim); let uv = pair(s, *dim + 1u); *dim += 2u;
            let q = emit_sample(pk.x, uv.x, uv.y);
            if !q.ok { continue; }
            let to = q.p - o;
            let dist2 = dot(to, to);
            let dist = sqrt(dist2);
            wi = to / max(dist, 1e-30);
            let cos_l = abs(dot(q.n, wi));
            if dist <= 0.0 || cos_l <= 1e-6 || dot(ng, wi) <= 0.0 { continue; }
            reach = dist * (1.0 - 1e-5) - 4.0 * eps;
            let pl = q.pdf_area * dist2 / cos_l;
            let pb = b_pdf(b, ns, wo, wi);
            e = b_eval(b, ns, wo, wi) * q.rad * (pl / max(pl * pl + pb * pb, 1e-30));
        }
        if maxc(e) <= 0.0 { continue; }
        light += clamp_bounced(thr * e * transmittance(o, wi, eps, reach), rough);
    }
    return light;
}

// ---- one path (integrator.rs `follow`, without caustics, dispersion and translucency) ----

fn radiance(px: u32, py: u32, s: Smp, g: ptr<function, Px>) -> vec4f {
    let eps = P.scene.x; let far = P.scene.y;
    let j = pair(s, 0u);
    let lens = halton(s, LENS_DIM);
    let r0 = camera_ray(P.region.x + (f32(px) + j.x) * P.region.z, P.region.y + (f32(py) + j.y) * P.region.z, lens);
    var o = r0.o; var d = r0.d;
    var thr = vec3f(1.0);
    var light = vec3f(0.0);
    var alpha = 0.0;
    var straight = true;
    var media = Media(array<u32, 4>(0u, 0u, 0u, 0u), array<u32, 4>(0u, 0u, 0u, 0u), 0u);
    var dim = 1u;
    var passes = 0u;
    var depth = 0u;
    var rough = false;
    var last_pdf = 0.0;
    var specular = true;
    var guided = false;
    var after_fog = false;
    loop {
        if depth > P.flags.x { break; }
        let h = trace(o, d, eps, far, false);
        // fog: on the way to the surface (or out of the scene), in the air, the light may scatter in it first
        if has_fog() && m_top(media) == NONE {
            let sp = fog_span(o, d, eps, select(far, h.t, h.id != NONE));
            if sp.y > sp.x {
                // the glowing solids' light scattered along this stretch, from a point drawn by angle as seen from a
                // point of them (equiangular: densest where the ray passes the light)
                if P.counts.x > 0u {
                    let ab = rnd(s, dim); let cx = rnd(s, dim + 1u); dim += 2u;
                    let q = emit_sample(ab.x, ab.y, cx.x);
                    if q.ok {
                        let to0 = q.p - o;
                        let delta = dot(to0, d);
                        let dn = max(length(to0 - delta * d), 1e-9);
                        let ta = atan((sp.x - delta) / dn); let tb = atan((sp.y - delta) / dn);
                        let th = ta + cx.y * (tb - ta);
                        let t = clamp(delta + dn * tan(th), sp.x, sp.y);
                        let pdf_t = dn / (max(tb - ta, 1e-12) * (dn * dn + (t - delta) * (t - delta)));
                        let x = o + d * t;
                        let to = q.p - x;
                        let dist2 = dot(to, to);
                        let dist = sqrt(dist2);
                        let wi = to / max(dist, 1e-30);
                        let cos_l = abs(dot(q.n, wi));
                        if dist > 0.0 && cos_l > 1e-6 && pdf_t > 0.0 {
                            let reach = dist * (1.0 - 1e-5) - 4.0 * eps;
                            // fog from the stretch's start to the point, and on to the light
                            let fade = fog_pass(o, d, sp.x, t) * fog_pass(x, wi, 0.0, reach);
                            let k = sigma_at(x) * phase(dot(wi, d)) * fade * cos_l / (dist2 * q.pdf_area * pdf_t);
                            light += clamp_bounced(thr * P.fog_albedo.xyz * q.rad * solids_pass(x, wi, eps, reach) * k, rough);
                        }
                    }
                }
                let xi = rnd(s, dim).x; dim += 1u;
                let tf = fog_flight(o, d, sp.x, sp.y, xi);
                if tf >= 0.0 {
                    let x = o + d * tf;
                    if depth == 0u && passes == 0u { alpha = 1.0; }
                    straight = false;
                    thr *= P.fog_albedo.xyz;
                    light += direct(x, vec3f(0.0), Bsdf(0u, vec3f(0.0), 0.0, 1.0), vec3f(0.0, 0.0, 1.0), -d, thr, rough, s, &dim, true, d);
                    if depth == P.flags.x { break; }
                    let uv = pair(s, dim); dim += 1u;
                    let wi = sample_phase(d, uv.x, uv.y);
                    last_pdf = phase(dot(wi, d));
                    specular = false;
                    rough = true;
                    after_fog = true;
                    o = x;
                    d = wi;
                    depth += 1u;
                    continue;
                }
            }
        }
        if h.id == NONE {
            if straight {
                let least = clamp(minc(thr), 0.0, 1.0);
                alpha = 1.0 - least;
                light = max(light, vec3f(0.0)) + max(thr - least, vec3f(0.0));
            } else {
                var w = 1.0;
                if !specular && has_env() {
                    let pe = env_pdf(d);
                    w = last_pdf * last_pdf / max(last_pdf * last_pdf + pe * pe, 1e-30);
                }
                light += clamp_bounced(thr * sky(d) * w, rough);
            }
            if depth == 0u && passes == 0u { alpha = 0.0; }
            break;
        }
        let top = m_top(media);
        if top != NONE { thr *= exp(-looks[top].absorb * h.t); }
        if depth == 0u && passes == 0u { alpha = 1.0; }
        let sf = surface(o, d, h);
        let look = looks[sf.solid];
        if depth == 0u && passes == 0u && !guided {
            guided = true;
            (*g).albedo += sf.base; (*g).normal += sf.ns; (*g).depth += h.t; (*g).hits += 1.0;
        }
        let wo = -d;
        if maxc(look.emit) > 0.0 && !after_fog {
            var w = 1.0;
            if !specular {
                let pl = emit_pdf_area(sf.solid) * h.t * h.t / max(abs(dot(sf.ng, wo)), 1e-9);
                w = last_pdf * last_pdf / max(last_pdf * last_pdf + pl * pl, 1e-30);
            }
            light += clamp_bounced(thr * look.emit * w, rough);
        }
        if look.clear != 0u {
            passes += 1u;
            if passes > 24u { break; }
            if !m_is_interface(media, sf.solid, look.prio, sf.front) {
                if sf.front { media = m_enter(media, sf.solid, look.prio); } else { media = m_leave(media, sf.solid); }
                o = sf.p - sf.ng * (eps * 4.0);
                continue;
            }
            let beyond = m_beyond(media, sf.solid, look.prio, sf.front);
            var n_here = look.ior;
            if sf.front { n_here = select(looks[top].ior, 1.0, top == NONE); }
            let n_there = select(looks[beyond].ior, 1.0, beyond == NONE);
            let ch = pair(s, dim); dim += 1u;
            specular = true;
            var nx: Smpl;
            if look.frost > 0.0 {
                let uv = pair(s, dim); dim += 1u;
                nx = rough_interface(sf.ns, wo, n_here / n_there, look.frost, ch.x, uv.x, uv.y);
                if !nx.ok { break; }
                thr *= nx.w;
                if look.frost > 0.01 { straight = false; rough = true; }
            } else {
                nx = smooth_interface(sf.ns, wo, n_here / n_there, ch.x);
                if !nx.ok { break; }
            }
            let through = dot(nx.wi, sf.ng) < 0.0;
            if through {
                if sf.front { media = m_enter(media, sf.solid, look.prio); } else { media = m_leave(media, sf.solid); }
            } else {
                straight = false;
                depth += 1u;
            }
            o = sf.p + select(sf.ng, -sf.ng, through) * (eps * 4.0);
            d = nx.wi;
            continue;
        }
        straight = false;
        let b = Bsdf(look.kind, sf.base, look.coat, look.alpha);
        let org = sf.p + sf.ng * (eps * 4.0);
        light += direct(org, sf.ng, b, sf.ns, wo, thr, rough, s, &dim, false, vec3f(0.0));
        if depth == P.flags.x { break; }
        let lb = pair(s, dim); let uv = pair(s, dim + 1u); dim += 2u;
        let nx = b_sample(b, sf.ns, wo, lb.x, uv.x, uv.y);
        if !nx.ok || dot(nx.wi, sf.ng) <= 0.0 { break; }
        thr *= nx.w;
        rough = true;
        last_pdf = b_pdf(b, sf.ns, wo, nx.wi);
        specular = false;
        after_fog = false;
        if depth >= 2u {
            let p = min(maxc(thr), 0.95);
            let r = pair(s, dim); dim += 1u;
            if r.x >= p { break; }
            thr /= p;
        }
        o = org;
        d = nx.wi;
        depth += 1u;
    }
    light = select(vec3f(0.0), max(light, vec3f(0.0)), (light == light) & (abs(light) < vec3f(1e30)));
    return vec4f(light, alpha);
}

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u, @builtin(local_invocation_index) li: u32) {
    lane = li;
    let w = P.dims.x; let h = P.dims.y;
    if id.x >= w || id.y >= h { return; }
    let pixel = hash(P.flags.y ^ hash((id.y << 16u) ^ id.x ^ (id.y >> 16u) * 0x85ebca6bu));
    var acc = Px(vec4f(0.0), vec3f(0.0), 0.0, vec3f(0.0), 0.0);
    for (var k = 0u; k < P.dims.w; k++) {
        let s = Smp(pixel, P.dims.z + k);
        var g = Px(vec4f(0.0), vec3f(0.0), 0.0, vec3f(0.0), 0.0);
        let c = radiance(id.x, id.y, s, &g);
        acc.light += c;
        acc.albedo += g.albedo; acc.normal += g.normal; acc.depth += g.depth; acc.hits += g.hits;
    }
    sums[id.y * w + id.x] = acc;
}
