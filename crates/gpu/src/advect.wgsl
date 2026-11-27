// Particles carried by a field, moved and drawn on the GPU: the steps of splinx_math::particles in single precision.
// One thread per particle integrates it from its birth (RK4, steps of dt), keeps its latest points and draws its
// comet into integer sums per pixel (atomics, so the order doesn't matter); a second pass turns the sums into
// premultiplied RGBA8 as particles::resolve does.

struct U {
    count: u32,
    keep: u32,
    steps_max: u32,
    w: u32,
    h: u32,
    blend: u32,
    fade: u32,
    has_life: u32,
    dt: f32,
    tau: f32,
    life: f32,
    unit: f32,
    x0: f32,
    y1: f32,
    du: f32,
    ppt: f32,
    size: f32,
    width: f32,
    opacity: f32,
    speed_max: f32,
}

@group(0) @binding(0) var<uniform> u: U;
// per particle: start x, y, z and birth time
@group(0) @binding(1) var<storage, read> births: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read> P: array<vec4<f32>>;
@group(0) @binding(3) var<storage, read> palette: array<u32>;
@group(0) @binding(4) var<storage, read_write> sums: array<atomic<u32>>;
@group(0) @binding(5) var<storage, read_write> outp: array<u32>;

// REAL_PRELUDE
// FIELD

const MAX_KEEP: u32 = 64u;

fn f3(x: vec3<f32>, t: f32) -> vec3<f32> {
    return field0(vec4<f32>(x, t)).xyz;
}

fn rk4(x: vec3<f32>, t: f32, h: f32) -> vec3<f32> {
    let k1 = f3(x, t);
    let k2 = f3(x + k1 * (h * 0.5), t + h * 0.5);
    let k3 = f3(x + k2 * (h * 0.5), t + h * 0.5);
    let k4 = f3(x + k3 * h, t + h);
    return x + (k1 + 2.0 * k2 + 2.0 * k3 + k4) * (h / 6.0);
}

fn ok3(x: vec3<f32>) -> bool {
    // not NaN and not infinite
    return all(x == x) && all(abs(x) < vec3<f32>(3.0e38));
}

fn px(q: vec3<f32>) -> vec2<f32> {
    return vec2<f32>((q.x - u.x0) / u.du, (u.y1 - q.y) / u.du);
}

fn splat(a: vec2<f32>, b: vec2<f32>, ra: f32, rb: f32, oa: f32, ob: f32, rgb: vec3<u32>, cap: bool) {
    let r = max(max(ra, rb), 0.5) + 1.0;
    // a segment longer than this (a particle thrown far in a step) is left out, as on the CPU
    let ext = abs(b - a) + vec2<f32>(2.0 * r);
    if (!(ext.x <= 512.0 && ext.y <= 512.0)) {
        return;
    }
    let lo = floor(max(min(a, b) - vec2<f32>(r), vec2<f32>(0.0)));
    let hi = min(ceil(max(a, b) + vec2<f32>(r)), vec2<f32>(f32(u.w), f32(u.h)));
    if (hi.x <= lo.x || hi.y <= lo.y) {
        return;
    }
    let d = b - a;
    let len2 = dot(d, d);
    for (var j = u32(lo.y); j < u32(hi.y); j = j + 1u) {
        for (var i = u32(lo.x); i < u32(hi.x); i = i + 1u) {
            let p = vec2<f32>(f32(i) + 0.5, f32(j) + 0.5);
            var t = 1.0;
            var dist = 0.0;
            if (len2 <= 1e-12) {
                dist = length(p - b);
            } else {
                t = dot(p - a, d) / len2;
                if (!cap && (t < 0.0 || t >= 1.0)) {
                    continue;
                }
                t = clamp(t, 0.0, 1.0);
                dist = length(p - (a + d * t));
            }
            var rr = ra + (rb - ra) * t;
            var thin = 1.0;
            if (rr < 0.5) {
                thin = rr * 2.0;
                rr = 0.5;
            }
            let c = clamp(rr + 0.5 - dist, 0.0, 1.0) * thin * (oa + (ob - oa) * t);
            if (c <= 0.0) {
                continue;
            }
            let k = u32(round(c * u.unit));
            if (k == 0u) {
                continue;
            }
            let at = (j * u.w + i) * 4u;
            atomicAdd(&sums[at], k);
            atomicAdd(&sums[at + 1u], k * rgb.x);
            atomicAdd(&sums[at + 2u], k * rgb.y);
            atomicAdd(&sums[at + 3u], k * rgb.z);
        }
    }
}

@compute @workgroup_size(64)
fn advect(@builtin(global_invocation_id) gid: vec3<u32>) {
    let i = gid.x;
    if (i >= u.count) {
        return;
    }
    let b = births[i];
    let birth = b.w;
    let age = u.tau - birth;
    let want = min(u32(max(floor(age / u.dt), 0.0)), u.steps_max);
    var ring: array<vec3<f32>, 66>;
    let n_ring = u.keep + 1u;
    var head = 0u;
    var count = 0u;
    var x = b.xyz;
    ring[0] = x;
    head = 1u % n_ring;
    count = 1u;
    var steps = 0u;
    var dead = false;
    for (var s = 0u; s < want; s = s + 1u) {
        let t = birth + f32(s) * u.dt;
        let y = rk4(x, t, u.dt);
        if (!ok3(y)) {
            dead = true;
            break;
        }
        x = y;
        steps = steps + 1u;
        ring[head] = x;
        head = (head + 1u) % n_ring;
        count = count + 1u;
    }
    if (dead) {
        return;
    }
    let rest = age - f32(steps) * u.dt;
    var top = x;
    if (rest > 0.0 && rest < u.dt) {
        top = rk4(x, birth + f32(steps) * u.dt, rest);
    }
    if (!ok3(top)) {
        return;
    }
    // the trail, oldest first: the kept points before x, x, then the head
    var pts: array<vec3<f32>, 66>;
    let take = min(u.keep, count - 1u);
    var n = 0u;
    for (var j = 0u; j < take; j = j + 1u) {
        let back = take - j + 1u;
        pts[n] = ring[(head + n_ring * 2u - back) % n_ring];
        n = n + 1u;
    }
    pts[n] = x;
    n = n + 1u;
    if (any(top != x)) {
        pts[n] = top;
        n = n + 1u;
    }
    let v = f3(top, u.tau);
    let speed = length(v);
    var uu = 1.0;
    if (u.speed_max > 0.0) {
        uu = clamp(speed / u.speed_max, 0.0, 1.0);
    }
    let c = palette[u32(round(uu * 255.0))];
    let rgb = vec3<u32>(c & 255u, (c >> 8u) & 255u, (c >> 16u) & 255u);
    var agef = 0.5;
    if (u.has_life == 1u) {
        agef = clamp(age / u.life, 0.0, 1.0);
    }
    var env = 1.0;
    if (u.fade == 1u) {
        env = clamp(min(agef / 0.1, (1.0 - agef) / 0.1), 0.0, 1.0);
    }
    let o = clamp(u.opacity, 0.0, 1.0) * env;
    if (o <= 0.0) {
        return;
    }
    let width = max(u.width * 0.5 * u.ppt, 0.0);
    if (n >= 2u && width > 0.0) {
        for (var k = 0u; k + 1u < n; k = k + 1u) {
            let fa = f32(k) / f32(n - 1u);
            let fb = f32(k + 1u) / f32(n - 1u);
            splat(px(pts[k]), px(pts[k + 1u]), width * (0.33 + 0.67 * fa), width * (0.33 + 0.67 * fb), o * fa, o * fb, rgb, false);
        }
    }
    let hr = max(u.size * u.ppt, 0.0);
    if (hr > 0.0) {
        let h = px(pts[n - 1u]);
        splat(h, h, hr, hr, o, o, rgb, true);
    }
}

@compute @workgroup_size(8, 8)
fn resolve(@builtin(global_invocation_id) gid: vec3<u32>) {
    if (gid.x >= u.w || gid.y >= u.h) {
        return;
    }
    let p = gid.y * u.w + gid.x;
    let at = p * 4u;
    let a = f32(atomicLoad(&sums[at])) / u.unit;
    if (a <= 0.0) {
        outp[p] = 0u;
        return;
    }
    let rgb = vec3<f32>(f32(atomicLoad(&sums[at + 1u])), f32(atomicLoad(&sums[at + 2u])), f32(atomicLoad(&sums[at + 3u]))) / (u.unit * 255.0);
    var alpha = min(a, 1.0);
    var col = rgb / a * alpha;
    if (u.blend == 1u) {
        col = min(rgb, vec3<f32>(1.0));
        alpha = max(max(min(a, 1.0), col.x), max(col.y, col.z));
    }
    let a8 = u32(clamp(round(alpha * 255.0), 0.0, 255.0));
    let r8 = min(u32(clamp(round(col.x * 255.0), 0.0, 255.0)), a8);
    let g8 = min(u32(clamp(round(col.y * 255.0), 0.0, 255.0)), a8);
    let b8 = min(u32(clamp(round(col.z * 255.0), 0.0, 255.0)), a8);
    outp[p] = r8 | (g8 << 8u) | (b8 << 16u) | (a8 << 24u);
}
