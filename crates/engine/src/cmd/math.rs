//! Complex functions (`math.*`): f(z) typed as text ([`splinx_math::Program`]) evaluated at points, and its zeros
//! and poles in a window. Parameters are complex numbers given by name: `a` is `params.a + i params.aIm`.

use serde_json::{Map, Value, json};
use splinx_doc::NodeId;
use splinx_math::{C, Program, c, zeros_poles};
use splinx_render::effects;

use super::*;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            query "math.eval",
            "Evaluate f(z)",
            [],
            None,
            "{f: text (f(z): z, i, pi, e, numbers, + - * / ^ (or **), exp, log, sqrt, sin, cos, tan, sinh, cosh, tanh, asin, acos, atan, gamma, zeta, mobius(z, a, b, c, d), conj, re, im, abs, arg; any other name is a parameter), z: [re, im] or [[re, im], …] (at most 100000), params?: {a: re, aIm: im, …} (missing: 0)} f at the points, principal branches (log and sqrt cut on the negative reals) → {values: [[re, im] | null (not finite)], params: [names f uses]}",
            always,
            eval
        ),
        cmd!(
            query "math.zeros",
            "Zeros and Poles",
            [],
            None,
            "{f: text (as math.eval), window?: [x0, y0, x1, y1] (data units, y up; default [-2, -2, 2, 2]), params?: {…}, cells?: int (cells across the longer side, 4–256, default 64)} the zeros and poles of f in the window by the argument principle (the turn of f's phase round each cell), refined by Newton's method; cells a branch cut crosses are skipped → {zeros: [{at: [re, im], order}], poles: [{at, order}]}",
            always,
            zeros
        ),
        cmd!(
            "math.domainColor",
            "Domain Coloring",
            [],
            None,
            "{ids?: [id] (else a new rectangle: x?, y?, width?: 480, height?: 270, centred on the first artboard), f?: text (as math.eval), functions?: [text] (more functions; step blends from one to the next), step?, cx?, cy?: the window's centre, span?: its width in data units (4; the height follows the box), palette?: splinx|perceptual|classic, modulus?: lines|shade|none, base?: 2, phaseLines?: n, lineWidth?: pt, strength?: 0–1, brightness?, background?: hex, marks?: bool (rings on zeros, crosses on poles), markColor?: hex, <parameter>?: number (each name f uses, and <name>Im)} an Effect › Mathematics › Domain Coloring live effect: the object's box shows f(z) coloured by its phase, the modulus as contour rings a constant width; settings given are merged into an effect already there. Every number is keyable (effect:math.domainColor:/a); one undo step → {ids, params: [names f uses]}",
            has_doc,
            domain_color
        ),
        cmd!(
            "math.conformalMap",
            "Conformal Map",
            [],
            None,
            "{ids: [id], f?: text (as math.eval), t?: 0–1 (1; 0: the art as it is), homotopy?: linear ((1 − t) z + t f(z)) | power (z^(1 + (k − 1) t), f unused) | custom (f with its parameter t set to t), k?: 2, cx?, cy?: the window's centre (0, 0), span?: its width across the art's box (4), tolerance?: pt (0.25), clip?: bool (true: cut to the art's box), <parameter>?: number (each name f uses, and <name>Im)} an Effect › Mathematics › Conformal Map live effect: the art (paths, type, groups) pushed through a complex map, fills and strokes kept, sampled where its image bends so lines stay smooth, broken at poles and branch cuts; settings merge into an effect already there. Every number is keyable (effect:math.conformalMap:/t); one undo step → {ids, params}",
            has_doc,
            conformal_map
        ),
        cmd!(
            "math.grid",
            "Conformal Grid",
            [],
            None,
            "{x?, y?, width?: 400, height?: 400 (centred on the first artboard), cx?, cy?, span?: the window (as math.conformalMap; the height follows the box), step?: data units between lines (0.5), minor?: lines between (2), axes?: true, lineWidth?: pt (1), colors?: [x = c lines, y = c lines, axes] (sky, violet, soft), f?, t?, homotopy?, k?, tolerance?, clip?, <parameter>?} a grid of the window's lines x = c and y = c (minor ones fainter, the axes) grouped, with a Conformal Map effect on the group; one undo step → {id, lines, params}",
            has_doc,
            grid
        ),
    ]
}

/// The most points `math.eval` takes at once.
const MAX_POINTS: usize = 100_000;

/// `f` compiled, with its parameters' values from `params`.
pub(crate) fn program(cmd: &str, p: &Value) -> Result<(Program, Vec<C>)> {
    let src = p.get("f").and_then(Value::as_str).ok_or_else(|| bad(cmd, "f: an expression in z, e.g. \"(z^2 - 1)/(z^2 + 1)\""))?;
    let prog = Program::compile(src).map_err(|e| bad(cmd, format!("f: {e}")))?;
    let given = p.get("params");
    if given.is_some_and(|g| !g.is_object()) {
        return Err(bad(cmd, "params: an object of numbers by name ({a: 1, aIm: 0.5})"));
    }
    let vals = prog.param_values(|k| given.and_then(|g| g.get(k)).and_then(Value::as_f64).filter(|v| v.is_finite()));
    Ok((prog, vals))
}

fn point(v: &Value) -> Option<C> {
    let a = v.as_array()?;
    let (re, im) = (a.first()?.as_f64()?, a.get(1)?.as_f64()?);
    (a.len() == 2 && re.is_finite() && im.is_finite()).then_some(c(re, im))
}

fn json_c(z: C) -> Value {
    if z.is_finite() { json!([z.re, z.im]) } else { Value::Null }
}

fn eval(_: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "math.eval";
    let (prog, vals) = program(CMD, p)?;
    let zs = p.get("z").ok_or_else(|| bad(CMD, "z: [re, im] or a list of them"))?;
    let one = point(zs);
    let pts: Vec<C> = match one {
        Some(z) => vec![z],
        None => {
            let list = zs.as_array().ok_or_else(|| bad(CMD, "z: [re, im] or a list of them"))?;
            if list.len() > MAX_POINTS {
                return Err(bad(CMD, format!("z: at most {MAX_POINTS} points")));
            }
            list.iter().map(|v| point(v).ok_or_else(|| bad(CMD, "z: each point [re, im], finite numbers"))).collect::<Result<_>>()?
        }
    };
    let mut scratch = Vec::with_capacity(prog.ops().len());
    let values: Vec<Value> = pts.iter().map(|&z| json_c(prog.eval_with(z, &vals, &mut scratch))).collect();
    Ok(json!({"values": values, "params": prog.params()}))
}

/// A window `[x0, y0, x1, y1]` from `p[key]` (default `[-2, -2, 2, 2]`).
pub(crate) fn window(cmd: &str, p: &Value, key: &str) -> Result<[f64; 4]> {
    let Some(v) = p.get(key) else { return Ok([-2.0, -2.0, 2.0, 2.0]) };
    let a: Vec<f64> = v.as_array().map(|a| a.iter().filter_map(Value::as_f64).filter(|x| x.is_finite()).collect()).unwrap_or_default();
    match a.as_slice() {
        [x0, y0, x1, y1] if x1 > x0 && y1 > y0 && (x1 - x0) < 1e12 && (y1 - y0) < 1e12 => Ok([*x0, *y0, *x1, *y1]),
        _ => Err(bad(cmd, format!("{key}: [x0, y0, x1, y1] with x0 < x1 and y0 < y1"))),
    }
}

fn zeros(_: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "math.zeros";
    let (prog, vals) = program(CMD, p)?;
    let win = window(CMD, p, "window")?;
    let cells = match p.get("cells") {
        None => 64,
        Some(v) => v.as_u64().filter(|n| (4..=256).contains(n)).ok_or_else(|| bad(CMD, "cells: a whole number 4–256"))? as usize,
    };
    let f = |z: C| prog.eval(z, &vals);
    let roots = zeros_poles(&f, win, cells);
    let item = |r: &splinx_math::Root| json!({"at": [r.at.re, r.at.im], "order": r.order.abs()});
    Ok(json!({
        "zeros": roots.iter().filter(|r| r.order > 0).map(item).collect::<Vec<_>>(),
        "poles": roots.iter().filter(|r| r.order < 0).map(item).collect::<Vec<_>>(),
    }))
}

/// The domain colouring's settings that are numbers, with their ranges.
const DOMAIN_NUMBERS: [(&str, f64, f64); 9] = [
    ("step", 0.0, 16.0),
    ("cx", -1e12, 1e12),
    ("cy", -1e12, 1e12),
    ("span", 1e-12, 1e12),
    ("base", 1.0001, 1e6),
    ("phaseLines", 0.0, 360.0),
    ("lineWidth", 0.0, 50.0),
    ("strength", 0.0, 1.0),
    ("brightness", 0.0, 2.0),
];

/// The objects a `math.*` command works on: `ids`, else a new rectangle (`x`, `y`, `width`, `height`; centred on the
/// first artboard by default) with no paint of its own.
pub(crate) fn targets_or_rect(s: &mut Session, cmd: &str, p: &Value, size: (f64, f64)) -> Result<Vec<NodeId>> {
    if let Some(ids) = p.get("ids") {
        let list = ids.as_array().ok_or_else(|| bad(cmd, "ids: a list of object ids"))?;
        let doc = &s.doc()?.doc;
        let mut out = vec![];
        for v in list {
            let id = NodeId(v.as_u64().ok_or_else(|| bad(cmd, "ids: object ids"))?);
            if doc.node(id).is_none() {
                return Err(bad(cmd, format!("no object {}", id.0)));
            }
            out.push(id);
        }
        if out.is_empty() {
            return Err(bad(cmd, "ids: at least one object"));
        }
        return Ok(out);
    }
    let centre = s.doc()?.doc.artboards.first().map(|a| a.rect.center()).unwrap_or_default();
    let (w, h) = (f64_or(p, "width", size.0), f64_or(p, "height", size.1));
    if !(w > 0.0 && h > 0.0 && w < 1e6 && h < 1e6) {
        return Err(bad(cmd, "width, height: positive sizes in pt"));
    }
    let (x, y) = (f64_or(p, "x", centre.x - w / 2.0), f64_or(p, "y", centre.y - h / 2.0));
    let r = s.execute("shape.rectangle", &json!({"x": x, "y": y, "width": w, "height": h, "appearance": {"fill": null, "stroke": null}}))?;
    let id = r.get("id").and_then(Value::as_u64).ok_or_else(|| bad(cmd, "the rectangle wasn't made"))?;
    Ok(vec![NodeId(id)])
}

/// Run `f` as one undo step labelled `label` (commands inside it join it).
pub(crate) fn one_step<T>(s: &mut Session, label: &str, f: impl FnOnce(&mut Session) -> Result<T>) -> Result<T> {
    let opened = s.begin_transaction(label);
    let r = f(s);
    if opened {
        if r.is_ok() {
            s.end_transaction();
        } else {
            s.rollback_transaction();
        }
    }
    r
}

/// Put effect `id` with `given` (merged into what is there) on each node of `ids`, as the top effect of its kind.
pub(crate) fn put_effect(s: &mut Session, label: &str, ids: &[NodeId], effect: &str, given: &Map<String, Value>) -> Result<()> {
    s.edit(label, |d, _| {
        for id in ids {
            let Some(n) = d.node_mut(*id) else { continue };
            match n.appearance.effects.iter_mut().rev().find(|e| e.id == effect) {
                Some(e) => {
                    if let Value::Object(m) = &mut e.params {
                        m.extend(given.clone());
                    } else {
                        e.params = Value::Object(given.clone());
                    }
                    e.visible = true;
                }
                None => {
                    let e = effects::new_effect(effect, &Value::Object(given.clone()))
                        .ok_or_else(|| EngineError::Other(format!("no effect {effect}")))?;
                    n.appearance.effects.push(e);
                }
            }
        }
        Ok(())
    })
}

/// The settings and parameter numbers a `math.*` effect command was given, checked; `texts` are its text settings,
/// `numbers` its number settings, `flags` its true/false settings; any other key must be a parameter f uses (or its
/// `Im` part).
fn effect_params(
    cmd: &str,
    p: &Value,
    texts: &[&str],
    numbers: &[(&str, f64, f64)],
    flags: &[&str],
    skip: &[&str],
    uses: &[String],
) -> Result<Map<String, Value>> {
    let mut given = Map::new();
    let Some(obj) = p.as_object() else { return Ok(given) };
    for (k, v) in obj {
        if skip.contains(&k.as_str()) {
            continue;
        }
        if texts.contains(&k.as_str()) || k == "functions" {
            given.insert(k.clone(), v.clone());
        } else if let Some((_, lo, hi)) = numbers.iter().find(|n| n.0 == k) {
            let x = v.as_f64().filter(|x| (*lo..=*hi).contains(x)).ok_or_else(|| bad(cmd, format!("{k}: a number {lo}–{hi}")))?;
            given.insert(k.clone(), json!(x));
        } else if flags.contains(&k.as_str()) {
            given.insert(k.clone(), json!(v.as_bool().ok_or_else(|| bad(cmd, format!("{k}: true or false")))?));
        } else if uses.iter().any(|u| *u == *k || format!("{u}Im") == *k) {
            let x = v.as_f64().filter(|x| x.is_finite()).ok_or_else(|| bad(cmd, format!("{k}: a number (a parameter of f)")))?;
            given.insert(k.clone(), json!(x));
        } else {
            let mut known: Vec<&str> = skip.iter().chain(texts).chain(flags).copied().chain(numbers.iter().map(|n| n.0)).collect();
            known.extend(uses.iter().map(String::as_str));
            return Err(bad(cmd, format!("unknown parameter {k} (known: {}; any other name must be a parameter f uses)", known.join(", "))));
        }
    }
    Ok(given)
}

fn domain_color(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "math.domainColor";
    let ids = p.get("ids").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_u64).map(NodeId).collect::<Vec<_>>());
    // what the effect will be: the given settings over the first target's (or the defaults)
    let before = ids
        .as_ref()
        .and_then(|ids| ids.first())
        .and_then(|id| s.doc().ok()?.doc.node(*id)?.appearance.effects.iter().rev().find(|e| e.id == effects::DOMAIN_COLOR).map(|e| e.params.clone()))
        .unwrap_or_else(|| json!({}));
    let mut probe = effects::merged_params(effects::DOMAIN_COLOR, &before);
    if let (Value::Object(m), Some(o)) = (&mut probe, p.as_object()) {
        for (k, v) in o {
            m.insert(k.clone(), v.clone());
        }
    }
    let domain = effects::domain_of(&probe).map_err(|e| bad(CMD, e))?;
    let mut uses: Vec<String> = vec![];
    for (prog, _) in &domain.functions {
        for k in prog.params() {
            if !uses.contains(k) {
                uses.push(k.clone());
            }
        }
    }
    for key in ["palette", "modulus"] {
        if let Some(v) = p.get(key) {
            let ok: &[&str] = if key == "palette" { &["splinx", "perceptual", "classic"] } else { &["lines", "shade", "none"] };
            if !v.as_str().is_some_and(|s| ok.contains(&s)) {
                return Err(bad(CMD, format!("{key}: {}", ok.join(", "))));
            }
        }
    }
    let given = effect_params(
        CMD,
        p,
        &["f", "palette", "modulus", "background", "markColor"],
        &DOMAIN_NUMBERS,
        &["marks"],
        &["ids", "x", "y", "width", "height"],
        &uses,
    )?;
    let label = "Domain Coloring";
    let targets = one_step(s, label, |s| {
        let targets = targets_or_rect(s, CMD, p, (480.0, 270.0))?;
        put_effect(s, label, &targets, effects::DOMAIN_COLOR, &given)?;
        Ok(targets)
    })?;
    Ok(json!({"ids": targets.iter().map(|i| i.0).collect::<Vec<_>>(), "params": uses}))
}

/// The conformal map's settings that are numbers.
const MAP_NUMBERS: [(&str, f64, f64); 6] =
    [("t", -10.0, 10.0), ("k", -64.0, 64.0), ("cx", -1e12, 1e12), ("cy", -1e12, 1e12), ("span", 1e-12, 1e12), ("tolerance", 0.01, 10.0)];

/// The compiled f of a conformal map's settings (its parameters' names), checked.
fn map_uses(cmd: &str, p: &Value) -> Result<Vec<String>> {
    if p.get("homotopy").is_some_and(|h| !h.as_str().is_some_and(|h| ["linear", "power", "custom"].contains(&h))) {
        return Err(bad(cmd, "homotopy: linear, power or custom"));
    }
    let Some(f) = p.get("f") else { return Ok(vec![]) };
    let src = f.as_str().ok_or_else(|| bad(cmd, "f: an expression in z"))?;
    let prog = splinx_math::Program::compile(src).map_err(|e| bad(cmd, format!("f: {e}")))?;
    let custom = p.get("homotopy").and_then(Value::as_str) == Some("custom");
    if let Some(k) = prog.params().iter().find(|k| effects::CONFORMAL_KEYS.contains(&k.as_str()) && !(custom && *k == "t")) {
        return Err(bad(cmd, format!("f: {k} is one of the effect's own settings; call the parameter something else")));
    }
    Ok(prog.params().iter().filter(|k| *k != "t").cloned().collect())
}

fn conformal_map(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "math.conformalMap";
    let uses = map_uses(CMD, p)?;
    let given = effect_params(CMD, p, &["f", "homotopy"], &MAP_NUMBERS, &["clip"], &["ids"], &uses)?;
    if p.get("ids").is_none() {
        return Err(bad(CMD, "ids: the objects to map (math.grid makes a grid)"));
    }
    let label = "Conformal Map";
    let targets = one_step(s, label, |s| {
        let targets = targets_or_rect(s, CMD, p, (0.0, 0.0))?;
        put_effect(s, label, &targets, effects::CONFORMAL_MAP, &given)?;
        Ok(targets)
    })?;
    Ok(json!({"ids": targets.iter().map(|i| i.0).collect::<Vec<_>>(), "params": uses}))
}

/// The grid's colours: lines x = c, lines y = c, the axes.
const GRID_COLOURS: [&str; 3] = ["#1EAAF3", "#6B67EE", "#9C9AE8"];

fn grid(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "math.grid";
    let uses = map_uses(CMD, p)?;
    let given = effect_params(
        CMD,
        p,
        &["f", "homotopy"],
        &MAP_NUMBERS,
        &["clip"],
        &["x", "y", "width", "height", "step", "minor", "axes", "colors", "lineWidth"],
        &uses,
    )?;
    let step = f64_or(p, "step", 0.5);
    let minor = p.get("minor").map_or(Some(2), Value::as_u64).filter(|m| *m <= 10).ok_or_else(|| bad(CMD, "minor: subdivisions 0–10"))?;
    let lw = f64_or(p, "lineWidth", 1.0);
    if !(lw > 0.0 && lw < 50.0) {
        return Err(bad(CMD, "lineWidth: pt, above 0"));
    }
    let axes = bool_or(p, "axes", true);
    let colours: Vec<String> = match p.get("colors") {
        None => GRID_COLOURS.iter().map(|c| c.to_string()).collect(),
        Some(v) => {
            let a: Vec<String> = v.as_array().map(|a| a.iter().filter_map(Value::as_str).map(String::from).collect()).unwrap_or_default();
            if a.len() != 3 {
                return Err(bad(CMD, "colors: [lines x = c, lines y = c, axes] as hex"));
            }
            a
        }
    };
    let centre = s.doc()?.doc.artboards.first().map(|a| a.rect.center()).unwrap_or_default();
    let (w, h) = (f64_or(p, "width", 400.0), f64_or(p, "height", 400.0));
    if !(w > 0.0 && h > 0.0 && w < 1e6 && h < 1e6) {
        return Err(bad(CMD, "width, height: positive sizes in pt"));
    }
    let (x, y) = (f64_or(p, "x", centre.x - w / 2.0), f64_or(p, "y", centre.y - h / 2.0));
    let span = given.get("span").and_then(Value::as_f64).unwrap_or(4.0);
    let (cx, cy) = (given.get("cx").and_then(Value::as_f64).unwrap_or(0.0), given.get("cy").and_then(Value::as_f64).unwrap_or(0.0));
    let k = w / span;
    let (half_w, half_h) = (span / 2.0, span * h / w / 2.0);
    let fine = step / (minor as f64 + 1.0);
    if !(step > 0.0 && (2.0 * half_w / fine) <= 400.0 && (2.0 * half_h / fine) <= 400.0) {
        return Err(bad(CMD, "step: data units between lines, at most 400 lines across"));
    }
    // the lines, in data units: x = c (vertical) and y = c (horizontal); major every step, minor between, the axes
    let px = |u: f64| x + (u - (cx - half_w)) * k;
    let py = |v: f64| y + ((cy + half_h) - v) * k;
    let mut paths: Vec<(String, String, f64, f64)> = vec![]; // (d, colour, width, opacity)
    let lines = |vertical: bool| {
        let (lo, hi) = if vertical { (cx - half_w, cx + half_w) } else { (cy - half_h, cy + half_h) };
        let (mut major, mut minor_d, mut axis) = (String::new(), String::new(), String::new());
        let first = (lo / fine).ceil() as i64;
        let last = (hi / fine).floor() as i64;
        for n in first..=last {
            let c = n as f64 * fine;
            let seg = if vertical {
                format!("M{:.3} {:.3} L{:.3} {:.3} ", px(c), y, px(c), y + h)
            } else {
                format!("M{:.3} {:.3} L{:.3} {:.3} ", x, py(c), x + w, py(c))
            };
            let is_major = n % (minor as i64 + 1) == 0;
            if n == 0 && axes {
                axis.push_str(&seg);
            } else if is_major {
                major.push_str(&seg);
            } else {
                minor_d.push_str(&seg);
            }
        }
        let col = colours[usize::from(!vertical)].clone();
        (major, minor_d, axis, col)
    };
    for vertical in [true, false] {
        let (major, minor_d, axis, col) = lines(vertical);
        if !minor_d.is_empty() {
            paths.push((minor_d, col.clone(), 0.5 * lw, 0.45));
        }
        if !major.is_empty() {
            paths.push((major, col, lw, 1.0));
        }
        if !axis.is_empty() {
            paths.push((axis, colours[2].clone(), 1.4 * lw, 1.0));
        }
    }
    let label = "Conformal Grid";
    let id = one_step(s, label, |s| {
        let mut ids = vec![];
        for (d, col, width, opacity) in &paths {
            let r = s.execute(
                "path.create",
                &json!({"d": d.trim(), "closed": false, "appearance": {"fill": null, "stroke": col, "width": width, "opacity": opacity * 100.0}}),
            )?;
            ids.push(r.get("id").and_then(Value::as_u64).ok_or_else(|| bad(CMD, "a line wasn't made"))?);
        }
        let g = s.execute("object.group", &json!({"ids": ids}))?;
        let gid = g.get("id").and_then(Value::as_u64).map(NodeId).ok_or_else(|| bad(CMD, "the grid wasn't grouped"))?;
        put_effect(s, label, &[gid], effects::CONFORMAL_MAP, &given)?;
        Ok(gid)
    })?;
    Ok(json!({"id": id.0, "lines": paths.len(), "params": uses}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eval_one_point_and_many() {
        let mut s = Session::new();
        let r = s.execute("math.eval", &json!({"f": "(z^2 - a)/(z^2 + 1)", "z": [0.5, 0.25], "params": {"a": 1, "aIm": 0.5}})).unwrap();
        let z = c(0.5, 0.25);
        let want = (z * z - c(1.0, 0.5)) / (z * z + C::ONE);
        let got = &r["values"][0];
        assert!((got[0].as_f64().unwrap() - want.re).abs() < 1e-12 && (got[1].as_f64().unwrap() - want.im).abs() < 1e-12);
        assert_eq!(r["params"], json!(["a"]));
        let r = s.execute("math.eval", &json!({"f": "1/z", "z": [[0, 0], [2, 0]]})).unwrap();
        assert_eq!(r["values"], json!([null, [0.5, 0.0]]));
    }

    #[test]
    fn eval_reports_bad_input() {
        let mut s = Session::new();
        let err = s.execute("math.eval", &json!({"f": "sinn(z)", "z": [0, 0]})).unwrap_err().to_string();
        assert!(err.contains("no function sinn"), "{err}");
        assert!(s.execute("math.eval", &json!({"f": "z", "z": [0]})).is_err());
        assert!(s.execute("math.eval", &json!({"f": "z", "z": [0, 0], "params": 3})).is_err());
        assert!(s.execute("math.eval", &json!({"z": [0, 0]})).is_err());
    }

    #[test]
    fn zeros_and_poles_of_a_rational_function() {
        let mut s = Session::new();
        let r = s.execute("math.zeros", &json!({"f": "(z^2 - 1)/(z^2 + 1)"})).unwrap();
        assert_eq!(r["zeros"].as_array().unwrap().len(), 2);
        assert_eq!(r["poles"].as_array().unwrap().len(), 2);
        let at = r["poles"][1]["at"].as_array().unwrap();
        assert!(at[0].as_f64().unwrap().abs() < 1e-9 && (at[1].as_f64().unwrap() - 1.0).abs() < 1e-9);
        let r = s.execute("math.zeros", &json!({"f": "z^3", "window": [-1, -1, 1, 1]})).unwrap();
        assert_eq!(r["zeros"].as_array().unwrap().len(), 1);
        assert_eq!(r["zeros"][0]["order"], 3);
        assert!(r["zeros"][0]["at"][0].as_f64().unwrap().abs() < 1e-6);
        assert!(s.execute("math.zeros", &json!({"f": "z", "window": [1, 0, 0, 1]})).is_err());
        assert!(s.execute("math.zeros", &json!({"f": "z", "cells": 1000})).is_err());
    }

    /// The frames of a 64 × 32 document as PPM bodies.
    fn frames(s: &mut Session, tag: &str) -> Vec<Vec<u8>> {
        let dir = std::env::temp_dir().join(format!("splinx-math-{tag}-{}", std::process::id()));
        let r = s.execute("anim.renderFrames", &json!({"dir": dir.to_str().unwrap(), "format": "ppm", "threads": 1})).unwrap();
        let n = r["frames"].as_u64().or_else(|| r["count"].as_u64()).unwrap_or(0) as usize;
        let mut out = vec![];
        for k in 0..n.max(1) {
            let f = std::fs::read(dir.join(format!("f-{:05}.ppm", k + 1))).unwrap();
            out.push(f[f.len() - 64 * 32 * 3..].to_vec());
        }
        let _ = std::fs::remove_dir_all(&dir);
        out
    }

    #[test]
    fn domain_color_makes_a_keyable_live_effect() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 64, "height": 32})).unwrap();
        let r =
            s.execute("math.domainColor", &json!({"f": "z - a", "x": 0, "y": 0, "width": 64, "height": 32, "a": 0.5, "modulus": "none"})).unwrap();
        assert_eq!(r["params"], json!(["a"]));
        let id = r["ids"][0].as_u64().unwrap();
        // one undo step takes the rectangle and its effect away
        s.execute("edit.undo", &json!({})).unwrap();
        assert!(s.doc().unwrap().doc.node(NodeId(id)).is_none());
        s.execute("edit.redo", &json!({})).unwrap();
        // the window [-2, 2] × [-1, 1]: the zero at a = 0.5 sits at x = 40 pt
        s.execute("anim.settings", &json!({"duration": 1, "fps": 2, "loop": false})).unwrap();
        s.execute("anim.setKey", &json!({"ids": [id], "prop": "effect:math.domainColor:/a", "t": 0, "value": 0.5, "ease": "linear"})).unwrap();
        s.execute("anim.setKey", &json!({"ids": [id], "prop": "effect:math.domainColor:/a", "t": 1, "value": -0.5})).unwrap();
        let f = frames(&mut s, "key");
        assert!(f.len() >= 2);
        // left of the zero the phase is π (lilac-violet), right of it 0 (sky): look along the middle row
        let px = |f: &Vec<u8>, x: usize| [f[(16 * 64 + x) * 3], f[(16 * 64 + x) * 3 + 1], f[(16 * 64 + x) * 3 + 2]];
        let sky = |c: [u8; 3]| c[2] > 200 && c[0] < 60;
        assert!(sky(px(&f[0], 50)) && !sky(px(&f[0], 30)), "{:?} {:?}", px(&f[0], 50), px(&f[0], 30));
        // keyed to a = -0.5 at the end: x = 30 is now right of the zero
        let last = f.last().unwrap();
        assert!(sky(px(last, 30)), "{:?}", px(last, 30));
        // settings given again merge into the effect
        s.execute("math.domainColor", &json!({"ids": [id], "palette": "classic"})).unwrap();
        let n = s.doc().unwrap().doc.node(NodeId(id)).unwrap().clone();
        let e = n.appearance.effects.iter().find(|e| e.id == effects::DOMAIN_COLOR).unwrap();
        assert_eq!(e.params["palette"], "classic");
        assert_eq!(e.params["f"], "z - a");
        assert_eq!(n.appearance.effects.len(), 1);
    }

    #[test]
    fn domain_color_checks_what_it_is_given() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 64, "height": 32})).unwrap();
        for bad_p in [
            json!({"f": "sinn(z)"}),
            json!({"f": "z + base"}),
            json!({"palette": "rainbow"}),
            json!({"span": -1}),
            json!({"b": 2}),
            json!({"ids": [999]}),
            json!({"marks": "yes"}),
        ] {
            assert!(s.execute("math.domainColor", &bad_p).is_err(), "{bad_p}");
        }
        // nothing was left behind by the failures
        assert_eq!(s.doc().unwrap().doc.layers.iter().map(|l| l.children().map_or(0, |c| c.len())).sum::<usize>(), 0);
    }

    #[test]
    fn exports_and_expand_appearance_get_the_cpu_picture() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 64, "height": 32})).unwrap();
        let id = s.execute("math.domainColor", &json!({"f": "z", "x": 0, "y": 0, "width": 64, "height": 32})).unwrap()["ids"][0].as_u64().unwrap();
        s.execute("effect.expandAppearance", &json!({"ids": [id]})).unwrap();
        let doc = &s.doc().unwrap().doc;
        let n = doc.node(NodeId(id)).unwrap();
        assert!(matches!(n.kind, splinx_doc::NodeKind::Image(_)), "{:?}", n.kind);
    }

    #[test]
    fn grid_bends_through_f_as_t_is_keyed() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 64, "height": 32})).unwrap();
        s.execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 64, "height": 32, "appearance": {"fill": "#FFFFFF", "stroke": null}})).unwrap();
        let r = s
            .execute(
                "math.grid",
                &json!({"x": 0, "y": 0, "width": 64, "height": 32, "f": "z^2 + c", "c": 0.25, "t": 0, "step": 0.5, "minor": 0, "lineWidth": 1.5}),
            )
            .unwrap();
        let g = NodeId(r["id"].as_u64().unwrap());
        assert_eq!(r["params"], json!(["c"]));
        let n = s.doc().unwrap().doc.node(g).cloned().unwrap();
        assert!(matches!(n.kind, splinx_doc::NodeKind::Group { .. }));
        assert_eq!(n.appearance.effects[0].id, effects::CONFORMAL_MAP);
        // one undo step takes the whole grid away
        s.execute("edit.undo", &json!({})).unwrap();
        assert!(s.doc().unwrap().doc.node(g).is_none());
        s.execute("edit.redo", &json!({})).unwrap();
        s.execute("anim.settings", &json!({"duration": 1, "fps": 2, "loop": false})).unwrap();
        s.execute("anim.setKey", &json!({"ids": [g.0], "prop": "effect:math.conformalMap:/t", "t": 0, "value": 0, "ease": "linear"})).unwrap();
        s.execute("anim.setKey", &json!({"ids": [g.0], "prop": "effect:math.conformalMap:/t", "t": 1, "value": 1})).unwrap();
        let f = frames(&mut s, "grid");
        // at t = 0 the vertical lines are straight: a column on a line is dark from top to bottom
        let dark = |f: &Vec<u8>, x: usize, y: usize| f[(y * 64 + x) * 3] < 200;
        let straight = |f: &Vec<u8>| (0..64).any(|x| (0..32).all(|y| dark(f, x, y)));
        assert!(straight(&f[0]), "the identity keeps lines straight");
        assert!(!straight(f.last().unwrap()), "through z^2 + c the lines bend");
    }

    #[test]
    fn conformal_map_takes_any_art_and_checks_settings() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"width": 64, "height": 32})).unwrap();
        let id = s.execute("shape.ellipse", &json!({"x": 10, "y": 6, "width": 20, "height": 20})).unwrap()["id"].as_u64().unwrap();
        let r = s.execute("math.conformalMap", &json!({"ids": [id], "f": "exp(z)", "t": 0.5})).unwrap();
        assert_eq!(r["ids"], json!([id]));
        s.execute("math.conformalMap", &json!({"ids": [id], "homotopy": "power", "k": 3})).unwrap();
        let n = s.doc().unwrap().doc.node(NodeId(id)).unwrap().clone();
        let e = &n.appearance.effects[0];
        assert_eq!((e.params["f"].as_str(), e.params["homotopy"].as_str(), e.params["t"].as_f64()), (Some("exp(z)"), Some("power"), Some(0.5)));
        for bad_p in [
            json!({"f": "z"}),
            json!({"ids": [id], "f": "z + t"}),
            json!({"ids": [id], "homotopy": "spiral"}),
            json!({"ids": [id], "tolerance": 0}),
            json!({"ids": [id], "q": 1}),
        ] {
            assert!(s.execute("math.conformalMap", &bad_p).is_err(), "{bad_p}");
        }
        // custom: f may use t
        s.execute("math.conformalMap", &json!({"ids": [id], "f": "z + t * z^2", "homotopy": "custom"})).unwrap();
        for bad_p in [json!({"step": 0}), json!({"step": 0.001}), json!({"minor": 20}), json!({"colors": ["#000"]})] {
            assert!(s.execute("math.grid", &bad_p).is_err(), "{bad_p}");
        }
    }
}
