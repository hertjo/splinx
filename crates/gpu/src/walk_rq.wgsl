// The scene walked by the GPU's ray tracing hardware (ray queries): see trace.wgsl. The triangles went into the
// acceleration structure in the scene's order, so a hit's primitive index is the triangle's index.

@group(0) @binding(0) var acc: acceleration_structure;
var<private> lane: u32;

struct Walk { hit: Hit, through: vec3f }

fn walk(o: vec3f, d: vec3f, tmin: f32, tmax: f32, mode: u32) -> Walk {
    var r = Walk(Hit(tmax, NONE, 0.0, 0.0), vec3f(1.0));
    var rq: ray_query;
    if mode == 2u {
        // every surface along the ray, in any order: see-through ones absorb (a factor each, as in walk_bvh.wgsl),
        // the first opaque one found stops it
        rayQueryInitialize(&rq, acc, RayDesc(RAY_FLAG_FORCE_NO_OPAQUE, 0xffu, tmin, tmax, o, d));
        var log_pass = vec3f(0.0);
        while rayQueryProceed(&rq) {
            let c = rayQueryGetCandidateIntersection(&rq);
            let sh = shades[c.primitive_index];
            let look = looks[sh.solid];
            if look.clear == 0u {
                r.through = vec3f(0.0);
                r.hit = Hit(c.t, c.primitive_index, c.barycentrics.x, c.barycentrics.y);
                rayQueryTerminate(&rq);
                return r;
            }
            log_pass += look.absorb * select(-c.t, c.t, dot(d, sh.ng) < 0.0);
        }
        r.through = min(exp(log_pass), vec3f(1.0));
        return r;
    }
    var flags = RAY_FLAG_FORCE_OPAQUE;
    if mode == 1u { flags |= RAY_FLAG_TERMINATE_ON_FIRST_HIT; }
    rayQueryInitialize(&rq, acc, RayDesc(flags, 0xffu, tmin, tmax, o, d));
    rayQueryProceed(&rq);
    let c = rayQueryGetCommittedIntersection(&rq);
    if c.kind != RAY_QUERY_INTERSECTION_NONE {
        r.hit = Hit(c.t, c.primitive_index, c.barycentrics.x, c.barycentrics.y);
    }
    return r;
}

fn trace(o: vec3f, d: vec3f, tmin: f32, tmax: f32, any: bool) -> Hit {
    return walk(o, d, tmin, tmax, select(0u, 1u, any)).hit;
}

