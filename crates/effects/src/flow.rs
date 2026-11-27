//! Flowing Particles (`math.flow`): the object's box shows particles carried by a plane field
//! ([`splinx_math::particles`]): dots or comets, born at seeded places and moved by RK4 steps, so every frame is a
//! function of the time alone. The field is text with parameters read from the effect's numbers (keyable); `time`
//! is the flow's clock (`math.flow` gives it the expression `t`, so it runs with the Timeline) and `rate` scales it.
//! The renderer draws it at the output's resolution ([`flow_job`]), on the GPU on the canvas when there is one;
//! exports and Expand Appearance get the CPU's pixels ([`flow_image`]), the same on every machine.

use std::sync::Arc;

use serde_json::{Value, json};
use splinx_doc::{Effect, Node};
use splinx_geom::Rect;
use splinx_math::domain::View;
use splinx_math::field::Field;
use splinx_math::particles::{Blend, Look, MAX_PARTICLES, SPLINX_RAMP, Seeding, Swarm, ramp, typical_speed};

/// The effect's id.
pub const FLOW: &str = "math.flow";

/// The effect's own settings: the field may not use them as parameter names.
pub const FLOW_KEYS: [&str; 23] = [
    "f",
    "cx",
    "cy",
    "span",
    "time",
    "rate",
    "count",
    "life",
    "trail",
    "dt",
    "seed",
    "seeds",
    "ballX",
    "ballY",
    "radius",
    "points",
    "spread",
    "size",
    "tailWidth",
    "opacity",
    "colors",
    "speedMax",
    "blend",
];

/// Defaults (also the catalogue's).
pub fn flow_defaults() -> Value {
    json!({
        "f": "r2 = x^2 + y^2 + core\n[(-y - sink*x)/r2, (x - sink*y)/r2]", "core": 0.05, "sink": 0.15,
        "cx": 0.0, "cy": 0.0, "span": 6.4, "time": 0.0, "rate": 1.0,
        "count": 3000, "life": 3.0, "trail": 0.4, "dt": 0.01, "seed": 0, "seeds": "region",
        "ballX": 0.0, "ballY": 0.0, "radius": 0.5, "spread": 0.05,
        "size": 1.4, "tailWidth": 1.4, "opacity": 1.0, "speedMax": 0.0, "blend": "normal", "fade": true
    })
}

/// The catalogue's documentation.
pub const FLOW_DOC: &str = "{f: text [u, v] (a plane field in x, y and t, as the Vector Field effect; any other name is a parameter read from the effect's number of that name, keyable), cx, cy: the window's centre (0, 0), span: its width in data units (6.4; the height follows the box), time: the flow's clock (math.flow gives it the expression t), rate: flow time per unit of time (1), count: particles (3000, at most 100000), life: time units between a particle's births (3; 0: all born at the start, living on), trail: time units of comet tail (0.4; 0: dots), dt: RK4 step (0.01), seed: (0; a different seed, different places), seeds: \"region\"|\"grid\"|\"ball\"|\"points\" (where they are born: anywhere in the window, a jittered grid, a disc of radius about (ballX, ballY), or at points [[x, y], …] spread by spread), size: pt head radius (1.4), tailWidth: pt tail width at the head (1.4), opacity: 0–1, colors: [hex, …] (slow to fast; default the Splinx ramp; one colour: all alike), speedMax: the speed at the last colour (0: the field's 90th percentile in the window), blend: \"normal\"|\"add\" (add: overlapping comets glow), fade: bool (fade in and out over a tenth of a life)} the object's box shows particles carried by the field, each frame worked out from the time alone (seeded), so frames reproduce exactly; drawn on the GPU on the canvas, on the CPU for exports";

fn num(p: &Value, k: &str, d: f64) -> f64 {
    p.get(k).and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(d)
}

fn hex(s: &str) -> Option<[u8; 3]> {
    let h = s.trim_start_matches('#');
    if h.len() != 6 || !h.is_ascii() {
        return None;
    }
    let b = |i: usize| h.get(i..i + 2).and_then(|x| u8::from_str_radix(x, 16).ok());
    Some([b(0)?, b(2)?, b(4)?])
}

/// The field of the effect's parameters (or what is wrong).
pub fn flow_field(p: &Value) -> Result<Field, String> {
    let src = p.get("f").and_then(Value::as_str).unwrap_or("[0, 0]");
    let mut f = Field::compile(src, 2).map_err(|e| format!("f: {e}"))?;
    if let Some(k) = f.param_names().iter().find(|k| FLOW_KEYS.contains(&k.as_str()) || *k == "fade") {
        return Err(format!("f: {k} is one of the effect's own settings; call the parameter something else"));
    }
    f.set_params(|k| p.get(k).and_then(Value::as_f64), |_| None);
    Ok(f)
}

/// The window [x0, y0, x1, y1] of the effect over box `b`.
fn window(p: &Value, b: Rect) -> Option<[f64; 4]> {
    let span = num(p, "span", 6.4);
    if !(span > 0.0 && span < 1e12 && b.width() > 1e-6 && b.height() > 1e-6) {
        return None;
    }
    let (cx, cy) = (num(p, "cx", 0.0), num(p, "cy", 0.0));
    let hh = span * b.height() / b.width() / 2.0;
    Some([cx - span / 2.0, cy - hh, cx + span / 2.0, cy + hh])
}

/// The swarm and look of merged effect parameters `p` over box `b`, and the flow time now.
pub fn flow_of(p: &Value, b: Rect) -> Result<(Swarm, Look, f64), String> {
    let field = flow_field(p)?;
    let region = window(p, b).ok_or("the box or span is empty")?;
    let seeding = match p.get("seeds").and_then(Value::as_str).unwrap_or("region") {
        "grid" => Seeding::Grid,
        "ball" => Seeding::Ball { centre: [num(p, "ballX", 0.0), num(p, "ballY", 0.0), 0.0], radius: num(p, "radius", 0.5).abs() },
        "points" => {
            let pts: Vec<[f64; 3]> = p
                .get("points")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(|q| {
                            let q = q.as_array()?;
                            Some([q.first()?.as_f64()?, q.get(1)?.as_f64()?, 0.0])
                        })
                        .filter(|q| q[0].is_finite() && q[1].is_finite())
                        .take(10_000)
                        .collect()
                })
                .unwrap_or_default();
            if pts.is_empty() { Seeding::Region } else { Seeding::Points { points: pts, spread: num(p, "spread", 0.05).abs() } }
        }
        _ => Seeding::Region,
    };
    let swarm = Swarm {
        field,
        region,
        z_range: [0.0, 0.0],
        count: (num(p, "count", 3000.0).round().max(0.0) as usize).min(MAX_PARTICLES),
        life: num(p, "life", 3.0).clamp(0.0, 1e6),
        trail: num(p, "trail", 0.4).clamp(0.0, 1e6),
        dt: num(p, "dt", 0.01).clamp(1e-5, 100.0),
        seed: num(p, "seed", 0.0).round().clamp(0.0, 1e15) as u64,
        t0: 0.0,
        seeding,
    };
    let tau = num(p, "time", 0.0) * num(p, "rate", 1.0);
    let stops: Vec<[u8; 3]> =
        p.get("colors").and_then(Value::as_array).map(|a| a.iter().filter_map(|c| c.as_str().and_then(hex)).take(16).collect()).unwrap_or_default();
    let palette = if stops.is_empty() { ramp(&SPLINX_RAMP) } else { ramp(&stops) };
    let auto = num(p, "speedMax", 0.0);
    let look = Look {
        size: num(p, "size", 1.4).clamp(0.0, 200.0),
        width: num(p, "tailWidth", 1.4).clamp(0.0, 200.0),
        opacity: num(p, "opacity", 1.0).clamp(0.0, 1.0),
        speed_max: if stops.len() == 1 {
            0.0
        } else if auto > 0.0 {
            auto
        } else {
            typical_speed(&swarm.field, region, tau)
        },
        palette,
        blend: if p.get("blend").and_then(Value::as_str) == Some("add") { Blend::Add } else { Blend::Normal },
        fade: p.get("fade").and_then(Value::as_bool).unwrap_or(true),
    };
    Ok((swarm, look, tau))
}

/// The visible particle effect of `n`.
fn flow_effect(n: &Node) -> Option<&Effect> {
    n.appearance.effects.iter().rev().find(|e| e.visible && e.id == FLOW)
}

/// Does `n` show flowing particles?
pub fn has_flow(n: &Node) -> bool {
    flow_effect(n).is_some()
}

/// What the renderer needs to draw flowing particles.
#[derive(Clone, Debug)]
pub struct FlowJob {
    pub swarm: Arc<Swarm>,
    pub look: Arc<Look>,
    pub tau: f64,
    /// The object's box (page points).
    pub frame: Rect,
    /// The window's left and top edge and data units per pt.
    pub x0: f64,
    pub y1: f64,
    pub k: f64,
    /// Changes whenever the picture would.
    pub signature: u64,
}

impl FlowJob {
    /// The view of page pixels `(x0, y0, pt per pixel, w, h)`.
    pub fn view(&self, x0: f64, y0: f64, px: f64, w: u32, h: u32) -> View {
        View { x0: self.x0 + (x0 - self.frame.x0) * self.k, y1: self.y1 - (y0 - self.frame.y0) * self.k, du: px * self.k, w, h, ppt: 1.0 / px }
    }

    /// The particles over `v` on the CPU (premultiplied RGBA8).
    pub fn render_cpu(&self, v: &View) -> Option<Vec<u8>> {
        splinx_math::particles::render(&self.swarm.frame(self.tau), v, &self.look)
    }
}

/// `n`'s particles, ready to draw (None: none, or its field doesn't compile).
pub fn flow_job(n: &Node) -> Option<FlowJob> {
    let e = flow_effect(n)?;
    let p = crate::merged_params(&e.id, &e.params);
    let frame = n.geometric_bounds().filter(|r| r.width() > 0.0 && r.height() > 0.0)?;
    let (swarm, look, tau) = flow_of(&p, frame).ok()?;
    let [x0, _, x1, y1] = swarm.region;
    let signature = {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        p.to_string().hash(&mut h);
        [frame.x0, frame.y0, frame.x1, frame.y1].map(f64::to_bits).hash(&mut h);
        h.finish()
    };
    Some(FlowJob { swarm: Arc::new(swarm), look: Arc::new(look), tau, frame, x0, y1, k: (x1 - x0) / frame.width(), signature })
}

/// The most pixels an exported picture has (beyond, it is coarser).
const MAX_EXPORT_PIXELS: f64 = 16.0e6;

/// `n`'s particles as an embedded image at `ppi` (CPU pixels, the same on every machine), its size in pixels and its
/// placement on the page.
pub fn flow_image(n: &Node, ppi: f64) -> Option<(splinx_doc::ImageBlob, u32, u32, splinx_geom::Affine)> {
    let job = flow_job(n)?;
    let b = job.frame;
    let mut px = 72.0 / ppi.max(1.0);
    let count = (b.width() / px) * (b.height() / px);
    if count > MAX_EXPORT_PIXELS {
        px *= (count / MAX_EXPORT_PIXELS).sqrt();
    }
    let (w, h) = ((b.width() / px).ceil().max(1.0) as u32, (b.height() / px).ceil().max(1.0) as u32);
    let premul = job.render_cpu(&job.view(b.x0, b.y0, px, w, h))?;
    // images are stored straight
    let mut rgba = premul;
    for p in rgba.as_chunks_mut::<4>().0 {
        let a = u32::from(p[3]);
        if a > 0 && a < 255 {
            for c in &mut p[..3] {
                *c = ((u32::from(*c) * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
    let blob = splinx_doc::ImageBlob::from_rgba(w, h, rgba)?;
    Some((blob, w, h, splinx_geom::Affine::translate((b.x0, b.y0)) * splinx_geom::Affine::scale(px)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(params: Value) -> Node {
        let path = splinx_geom::PathData::from_bezpath(&kurbo::Shape::to_path(&kurbo::Rect::new(0.0, 0.0, 320.0, 180.0), 0.1));
        let mut n = Node::path(splinx_doc::NodeId(1), path, splinx_doc::Appearance::default());
        n.appearance.effects.push(crate::new_effect(FLOW, &params).unwrap());
        n
    }

    #[test]
    fn a_flow_job_draws_frames_that_depend_on_the_time() {
        let n = node(json!({"time": 1.0, "count": 500}));
        let job = flow_job(&n).unwrap();
        assert_eq!(job.swarm.count, 500);
        let v = job.view(0.0, 0.0, 1.0, 320, 180);
        assert!((v.x0 + 3.2).abs() < 1e-12 && (v.y1 - 1.8).abs() < 1e-12);
        let a = job.render_cpu(&v).unwrap();
        assert!(a.chunks(4).filter(|p| p[3] > 0).count() > 500);
        // the same time: the same pixels; another time: others
        assert_eq!(flow_job(&node(json!({"time": 1.0, "count": 500}))).unwrap().render_cpu(&v).unwrap(), a);
        assert_ne!(flow_job(&node(json!({"time": 1.5, "count": 500}))).unwrap().render_cpu(&v).unwrap(), a);
        // rate scales the clock
        let r = flow_job(&node(json!({"time": 0.5, "rate": 2.0, "count": 500}))).unwrap();
        assert_eq!(r.tau, 1.0);
        assert_eq!(r.render_cpu(&v).unwrap(), a);
        // exported as an image of the box
        let (_, w, h, _) = flow_image(&n, 72.0).unwrap();
        assert_eq!((w, h), (320, 180));
    }

    #[test]
    fn settings_are_read_and_bad_ones_draw_nothing() {
        let b = Rect::new(0.0, 0.0, 320.0, 180.0);
        let p = crate::merged_params(FLOW, &json!({"seeds": "ball", "ballX": 1.0, "radius": 0.2, "colors": ["#FF0000"], "blend": "add"}));
        let (s, look, _) = flow_of(&p, b).unwrap();
        assert!(matches!(s.seeding, Seeding::Ball { radius, .. } if radius == 0.2));
        assert_eq!(look.palette[0], [255, 0, 0]);
        assert_eq!(look.speed_max, 0.0);
        assert_eq!(look.blend, Blend::Add);
        let p = crate::merged_params(FLOW, &json!({"seeds": "points", "points": [[1, 0], [0, 1]]}));
        assert!(matches!(flow_of(&p, b).unwrap().0.seeding, Seeding::Points { ref points, .. } if points.len() == 2));
        assert!(flow_of(&crate::merged_params(FLOW, &json!({"f": "[y, -x*count]"})), b).unwrap_err().contains("own settings"));
        assert!(flow_job(&node(json!({"f": "[y"}))).is_none());
        assert!(flow_job(&node(json!({"span": 0.0}))).is_none());
        assert_eq!(flow_of(&crate::merged_params(FLOW, &json!({"count": 1e9})), b).unwrap().0.count, MAX_PARTICLES);
    }
}
