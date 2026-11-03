// The hierarchy walked in software (any GPU): see trace.wgsl.

// An inner node with both children: per child its box and (count 0) the inner node it is or (count > 0) its leaf's
// triangles from `first`.
struct Node { llo: vec3f, lfirst: u32, lhi: vec3f, lcount: u32, rlo: vec3f, rfirst: u32, rhi: vec3f, rcount: u32 }
@group(0) @binding(0) var<storage, read> nodes: array<Node>;

fn box_in(blo: vec3f, bhi: vec3f, o: vec3f, inv: vec3f, tmax: f32) -> f32 {
    let a = (blo - o) * inv;
    let b = (bhi - o) * inv;
    let lo = min(a, b);
    let hi = max(a, b);
    let t0 = max(max(lo.x, lo.y), max(lo.z, 0.0));
    let t1 = min(min(hi.x, hi.y), min(hi.z, tmax));
    return select(-1.0, t0, t0 <= t1);
}

// One walk through the hierarchy, three ways (`mode`): 0 the nearest triangle within (tmin, tmax); 1 whether
// anything is there (id NONE: nothing); 2 what of the light passes (see-through bodies absorb, anything opaque stops
// it: `through` 0). Absorption doesn't depend on the order the surfaces are met: going in at t₁ and out at t₂ of a body
// that absorbs a lets exp(−a (t₂ − t₁)) = exp(a t₁) exp(−a t₂) through, a factor per surface, so one walk in any order
// gives it (exact for bodies apart; overlapping ones, nested by priority, the CPU renders exactly).
struct Walk { hit: Hit, through: vec3f }

const STACK: u32 = 32u;
// The traversal stacks live in threadgroup memory (fast, on chip), STACK node indices per thread: an array indexed at
// run time in a thread's own memory would spill to device memory on most GPUs.
var<workgroup> stacks: array<u32, 2048>;   // 64 threads × STACK
var<private> lane: u32;

fn walk(o: vec3f, d: vec3f, tmin: f32, tmax: f32, mode: u32) -> Walk {
    var r = Walk(Hit(tmax, NONE, 0.0, 0.0), vec3f(1.0));
    if P.counts.y == 0u { return r; }
    // along an axis: a huge finite reciprocal, never 0 × ∞
    let big = select(vec3f(1e30), vec3f(-1e30), d < vec3f(0.0));
    let inv = select(1.0 / d, big, abs(d) < vec3f(1e-30));
    let base = lane * STACK;
    stacks[base] = 0u;
    var top = 1u;
    var log_pass = vec3f(0.0);
    loop {
        if top == 0u { break; }
        top -= 1u;
        let node = nodes[stacks[base + top]];
        let dl = box_in(node.llo, node.lhi, o, inv, r.hit.t);
        let dr = box_in(node.rlo, node.rhi, o, inv, r.hit.t);
        // the farther child first, then the nearer: a leaf's triangles tested at once, an inner node pushed (so the
        // nearer one, pushed last, is searched next)
        let near_left = dl <= dr || dr < 0.0;
        for (var side = 0u; side < 2u; side++) {
            let left = (side == 1u) == near_left;
            let dist = select(dr, dl, left);
            if dist < 0.0 || dist > r.hit.t { continue; }
            let first = select(node.rfirst, node.lfirst, left);
            let count = select(node.rcount, node.lcount, left);
            if count == 0u {
                if top < STACK { stacks[base + top] = first; top += 1u; }
                continue;
            }
            for (var k = first; k < first + count; k++) {
                let tr = tris[k];
                let p = cross(d, tr.e2);
                let det = dot(tr.e1, p);
                if abs(det) < 1e-20 { continue; }
                let inv_det = 1.0 / det;
                let s = o - tr.v0;
                let u = dot(s, p) * inv_det;
                if u < -1e-6 || u > 1.0 + 1e-6 { continue; }
                let q = cross(s, tr.e1);
                let v = dot(d, q) * inv_det;
                if v < -1e-6 || u + v > 1.0 + 1e-6 { continue; }
                let t = dot(tr.e2, q) * inv_det;
                if t > tmin && t < r.hit.t {
                    if mode == 2u {
                        let sh = shades[tr.id];
                        let look = looks[sh.solid];
                        if look.clear == 0u { r.through = vec3f(0.0); r.hit = Hit(t, tr.id, u, v); return r; }
                        // in (facing the ray): exp(+a t); out: exp(−a t)
                        log_pass += look.absorb * select(-t, t, dot(d, sh.ng) < 0.0);
                        continue;
                    }
                    r.hit = Hit(t, tr.id, u, v);
                    if mode == 1u { return r; }
                }
            }
        }
    }
    if mode == 2u { r.through = min(exp(log_pass), vec3f(1.0)); }
    return r;
}

fn trace(o: vec3f, d: vec3f, tmin: f32, tmax: f32, any: bool) -> Hit {
    return walk(o, d, tmin, tmax, select(0u, 1u, any)).hit;
}

