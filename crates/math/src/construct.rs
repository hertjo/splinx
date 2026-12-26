//! Dynamic geometry: a construction is a DAG of objects built from free points, evaluated in one pass.
//!
//! A [`Construction`] is made from named definitions ([`Def`]): free points, and objects built from others
//! (midpoints, feet, intersections, lines, perpendiculars, bisectors, tangents, circles, polygons, reflections,
//! rotations, translations, angles, measures, loci and marks). [`Construction::build`] resolves the names, checks
//! that each input is of the right sort (a foot needs a line, a tangent a circle) and orders the objects so each
//! comes after its inputs; a cycle or an unknown name is an error. [`Construction::eval`] then works out every
//! object's value ([`Val`]) in that order, once per frame: moving a free point moves everything built from it.
//!
//! Rules, ported from `splinx.math.construct` so the native objects land where the Python figures do:
//! - lines, segments and rays meet as whole lines; parallel lines don't meet ([`Val::None`]);
//! - two circles meet first on the left of the line from the first centre to the second, a line and a circle first
//!   in the line's direction. Both orders are continuous functions of the inputs, so a chosen intersection (`which`)
//!   never jumps to the other branch while things move; at tangency the two branches meet and part again on their own
//!   sides;
//! - near tangency the discriminant is snapped to 0 within a relative tolerance ([`TANGENT_TOL`]), so rounding never
//!   makes a touching pair flicker between one point and none;
//! - an object whose construction fails (lines that don't meet, a point inside the circle it should be tangent from)
//!   is [`Val::None`], and so is everything built from it, until it works again.
//!
//! Measures (lengths, angles, areas and formulas of them) are computed from the coordinates, not from drawn paths, so
//! they are exact up to `f64` rounding: three angles of a triangle add up to 180 to about 1e-13.

use std::collections::HashMap;

use crate::expr::Program;
use crate::{C, c};

/// A point in data units (y up).
pub type P = [f64; 2];

/// The most objects in a construction.
pub const MAX_OBJECTS: usize = 4096;
/// The most samples of one locus.
pub const MAX_SAMPLES: usize = 4000;
/// The most points of a polygon.
pub const MAX_POLYGON: usize = 256;
/// Discriminants within this share of the squared radius count as a tangency (one double point).
pub const TANGENT_TOL: f64 = 1e-9;

/// How far a line reaches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Extent {
    Line,
    Segment,
    Ray,
}

/// The value of an object.
#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    /// Undefined: its construction failed here (or an input's did).
    None,
    Point(P),
    /// Through `p` and `q` (a segment from `p` to `q`, a ray from `p` through `q`).
    Line {
        p: P,
        q: P,
        extent: Extent,
    },
    /// Centre, radius, and the angle (radians) of the point it was drawn through: a compass starts there.
    Circle {
        c: P,
        r: f64,
        start: f64,
    },
    /// An arc of the circle about `c` of radius `r`, counter-clockwise from angle `a0` to `a1` (radians, a1 ≥ a0).
    Arc {
        c: P,
        r: f64,
        a0: f64,
        a1: f64,
    },
    Polygon(Vec<P>),
    /// The angle at `v` from the ray `v a` to the ray `v b`, and its size in degrees (0–180).
    Angle {
        a: P,
        v: P,
        b: P,
        deg: f64,
    },
    /// A measure (a length, an area, an angle in degrees, a formula of them).
    Number(f64),
    /// A locus: runs of points, broken where the point was undefined.
    Curve(Vec<Vec<P>>),
    /// Marks on the segment `p q`: `n` ticks (equal lengths) or `n` arrowheads (parallel lines).
    Mark {
        p: P,
        q: P,
        n: u32,
        parallel: bool,
    },
}

impl Val {
    /// The point, if this is one.
    pub fn point(&self) -> Option<P> {
        match self {
            Val::Point(p) => Some(*p),
            _ => None,
        }
    }

    /// The number, if this is a measure (an angle gives its degrees).
    pub fn number(&self) -> Option<f64> {
        match self {
            Val::Number(x) => Some(*x),
            Val::Angle { deg, .. } => Some(*deg),
            _ => None,
        }
    }

    pub fn is_none(&self) -> bool {
        matches!(self, Val::None)
    }
}

/// What sort of value an object has, for checking inputs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Point,
    Line,
    Circle,
    Arc,
    Polygon,
    Angle,
    Number,
    Curve,
    Mark,
}

impl Sort {
    pub fn name(self) -> &'static str {
        match self {
            Sort::Point => "point",
            Sort::Line => "line",
            Sort::Circle => "circle",
            Sort::Arc => "arc",
            Sort::Polygon => "polygon",
            Sort::Angle => "angle",
            Sort::Number => "measure",
            Sort::Curve => "locus",
            Sort::Mark => "mark",
        }
    }
}

/// A number of a free object that a locus can run over (and the Timeline can key).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Param {
    X,
    Y,
    T,
    Angle,
}

impl Param {
    pub fn parse(s: &str) -> Option<Param> {
        Some(match s {
            "x" => Param::X,
            "y" => Param::Y,
            "t" => Param::T,
            "angle" => Param::Angle,
            _ => return None,
        })
    }
}

/// An object's definition. `R` names its inputs: object names as given (`String`), or indices once built (`usize`).
#[derive(Clone, Debug, PartialEq)]
pub enum Kind<R> {
    /// A free point.
    Point {
        x: f64,
        y: f64,
    },
    /// A point on a circle (`t` radians), an arc (0–1 along it) or a line (0 at its first point, 1 at its second).
    On {
        of: R,
        t: f64,
    },
    Midpoint(R, R),
    /// The foot of the perpendicular from a point to a line.
    Foot(R, R),
    /// An intersection of two lines or circles: `which` 0 or 1 ([`Val`] docs give the order).
    Intersect {
        a: R,
        b: R,
        which: usize,
    },
    Centroid(R, R, R),
    Circumcenter(R, R, R),
    Orthocenter(R, R, R),
    Incenter(R, R, R),
    /// The line through two points (or the segment, the ray).
    Line(R, R, Extent),
    /// The line through a point perpendicular to a line.
    Perpendicular {
        line: R,
        through: R,
    },
    /// The line through a point parallel to a line.
    Parallel {
        line: R,
        through: R,
    },
    /// The perpendicular bisector of two points.
    Bisector(R, R),
    /// The ray halving the angle a v b.
    AngleBisector(R, R, R),
    /// A tangent from a point to a circle (`which` 0 or 1: the touching point counter-clockwise or clockwise of the
    /// centre's direction); from a point on the circle, the tangent there.
    Tangent {
        circle: R,
        from: R,
        which: usize,
    },
    /// The circle about a centre through a point.
    Circle {
        center: R,
        through: R,
    },
    /// The circle about a centre with a radius (data units).
    CircleR {
        center: R,
        r: f64,
    },
    Circumcircle(R, R, R),
    Incircle(R, R, R),
    /// The arc of the circle about `center` through `from`, counter-clockwise to the ray toward `to`.
    Arc {
        center: R,
        from: R,
        to: R,
    },
    Polygon(Vec<R>),
    /// An object reflected in a line, or turned half way round a point.
    Reflect {
        obj: R,
        mirror: R,
    },
    /// An object turned about a point by `angle` degrees (counter-clockwise).
    Rotate {
        obj: R,
        center: R,
        angle: f64,
    },
    /// An object moved by `t` times the vector from one point to another.
    Translate {
        obj: R,
        from: R,
        to: R,
        t: f64,
    },
    /// The angle a v b (with its size in degrees).
    Angle(R, R, R),
    /// The distance between two points (or a segment's length).
    Length(R, Option<R>),
    /// The area of a polygon or circle.
    Area(R),
    /// A formula of measures: its names are the measures' names.
    Calc {
        program: Program,
        args: Vec<R>,
    },
    /// The path of `point` while `param` of the free object `driver` runs from `from` to `to` (`n` samples); with
    /// `trace`, only up to the driver's value now, so it grows behind the point as the driver is keyed.
    Locus {
        point: R,
        driver: R,
        param: Param,
        from: f64,
        to: f64,
        n: usize,
        trace: bool,
    },
    /// `n` equal-length ticks (or, `parallel`, arrowheads) on a segment or on the segment between two points.
    Mark {
        of: R,
        to: Option<R>,
        n: u32,
        parallel: bool,
    },
}

impl<R: Clone> Kind<R> {
    /// The inputs, in order.
    pub fn inputs(&self) -> Vec<R> {
        use Kind::*;
        match self {
            Point { .. } => vec![],
            On { of, .. } => vec![of.clone()],
            Midpoint(a, b) | Foot(a, b) | Line(a, b, _) | Bisector(a, b) => vec![a.clone(), b.clone()],
            Intersect { a, b, .. } => vec![a.clone(), b.clone()],
            Centroid(a, b, c) | Circumcenter(a, b, c) | Orthocenter(a, b, c) | Incenter(a, b, c) | AngleBisector(a, b, c) => {
                vec![a.clone(), b.clone(), c.clone()]
            }
            Circumcircle(a, b, c) | Incircle(a, b, c) | Angle(a, b, c) => vec![a.clone(), b.clone(), c.clone()],
            Perpendicular { line, through } | Parallel { line, through } => vec![line.clone(), through.clone()],
            Tangent { circle, from, .. } => vec![circle.clone(), from.clone()],
            Circle { center, through } => vec![center.clone(), through.clone()],
            CircleR { center, .. } => vec![center.clone()],
            Arc { center, from, to } => vec![center.clone(), from.clone(), to.clone()],
            Polygon(v) => v.clone(),
            Reflect { obj, mirror } => vec![obj.clone(), mirror.clone()],
            Rotate { obj, center, .. } => vec![obj.clone(), center.clone()],
            Translate { obj, from, to, .. } => vec![obj.clone(), from.clone(), to.clone()],
            Length(a, b) => std::iter::once(a.clone()).chain(b.clone()).collect(),
            Area(a) => vec![a.clone()],
            Calc { args, .. } => args.clone(),
            Locus { point, driver, .. } => vec![point.clone(), driver.clone()],
            Mark { of, to, .. } => std::iter::once(of.clone()).chain(to.clone()).collect(),
        }
    }

    /// The same definition with its inputs renamed by `f` (in [`Kind::inputs`] order).
    fn map<S>(&self, f: &mut impl FnMut(&R) -> S) -> Kind<S> {
        use Kind::*;
        match self {
            Point { x, y } => Point { x: *x, y: *y },
            On { of, t } => On { of: f(of), t: *t },
            Midpoint(a, b) => Midpoint(f(a), f(b)),
            Foot(a, b) => Foot(f(a), f(b)),
            Intersect { a, b, which } => Intersect { a: f(a), b: f(b), which: *which },
            Centroid(a, b, c) => Centroid(f(a), f(b), f(c)),
            Circumcenter(a, b, c) => Circumcenter(f(a), f(b), f(c)),
            Orthocenter(a, b, c) => Orthocenter(f(a), f(b), f(c)),
            Incenter(a, b, c) => Incenter(f(a), f(b), f(c)),
            Line(a, b, e) => Line(f(a), f(b), *e),
            Perpendicular { line, through } => Perpendicular { line: f(line), through: f(through) },
            Parallel { line, through } => Parallel { line: f(line), through: f(through) },
            Bisector(a, b) => Bisector(f(a), f(b)),
            AngleBisector(a, b, c) => AngleBisector(f(a), f(b), f(c)),
            Tangent { circle, from, which } => Tangent { circle: f(circle), from: f(from), which: *which },
            Circle { center, through } => Circle { center: f(center), through: f(through) },
            CircleR { center, r } => CircleR { center: f(center), r: *r },
            Circumcircle(a, b, c) => Circumcircle(f(a), f(b), f(c)),
            Incircle(a, b, c) => Incircle(f(a), f(b), f(c)),
            Arc { center, from, to } => Arc { center: f(center), from: f(from), to: f(to) },
            Polygon(v) => Polygon(v.iter().map(&mut *f).collect()),
            Reflect { obj, mirror } => Reflect { obj: f(obj), mirror: f(mirror) },
            Rotate { obj, center, angle } => Rotate { obj: f(obj), center: f(center), angle: *angle },
            Translate { obj, from, to, t } => Translate { obj: f(obj), from: f(from), to: f(to), t: *t },
            Angle(a, b, c) => Angle(f(a), f(b), f(c)),
            Length(a, b) => Length(f(a), b.as_ref().map(&mut *f)),
            Area(a) => Area(f(a)),
            Calc { program, args } => Calc { program: program.clone(), args: args.iter().map(&mut *f).collect() },
            Locus { point, driver, param, from, to, n, trace } => {
                Locus { point: f(point), driver: f(driver), param: *param, from: *from, to: *to, n: *n, trace: *trace }
            }
            Mark { of, to, n, parallel } => Mark { of: f(of), to: to.as_ref().map(&mut *f), n: *n, parallel: *parallel },
        }
    }

    /// The kind's name, as the commands spell it.
    pub fn name(&self) -> &'static str {
        use Kind::*;
        match self {
            Point { .. } => "point",
            On { .. } => "on",
            Midpoint(..) => "midpoint",
            Foot(..) => "foot",
            Intersect { .. } => "intersect",
            Centroid(..) => "centroid",
            Circumcenter(..) => "circumcenter",
            Orthocenter(..) => "orthocenter",
            Incenter(..) => "incenter",
            Line(_, _, Extent::Line) => "line",
            Line(_, _, Extent::Segment) => "segment",
            Line(_, _, Extent::Ray) => "ray",
            Perpendicular { .. } => "perpendicular",
            Parallel { .. } => "parallel",
            Bisector(..) => "bisector",
            AngleBisector(..) => "angleBisector",
            Tangent { .. } => "tangent",
            Circle { .. } => "circle",
            CircleR { .. } => "circleR",
            Circumcircle(..) => "circumcircle",
            Incircle(..) => "incircle",
            Arc { .. } => "arc",
            Polygon(_) => "polygon",
            Reflect { .. } => "reflect",
            Rotate { .. } => "rotate",
            Translate { .. } => "translate",
            Angle(..) => "angle",
            Length(..) => "length",
            Area(_) => "area",
            Calc { .. } => "calc",
            Locus { .. } => "locus",
            Mark { parallel: false, .. } => "ticks",
            Mark { parallel: true, .. } => "parallelMarks",
        }
    }
}

/// One named definition.
#[derive(Clone, Debug, PartialEq)]
pub struct Def {
    pub id: String,
    pub kind: Kind<String>,
}

/// What went wrong building a construction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuildError {
    /// The object it is about (empty: the whole construction).
    pub id: String,
    pub message: String,
}

impl std::fmt::Display for BuildError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.id.is_empty() { write!(f, "{}", self.message) } else { write!(f, "{}: {}", self.id, self.message) }
    }
}

fn err(id: &str, message: impl Into<String>) -> BuildError {
    BuildError { id: id.to_string(), message: message.into() }
}

/// A construction built and ordered: objects come after their inputs.
#[derive(Clone, Debug)]
pub struct Construction {
    ids: Vec<String>,
    kinds: Vec<Kind<usize>>,
    sorts: Vec<Sort>,
    index: HashMap<String, usize>,
}

/// The sort a definition's value has, given its inputs' sorts (the first input's for transforms).
fn sort_of<R>(k: &Kind<R>, first: Option<Sort>) -> Sort {
    use Kind::*;
    match k {
        Point { .. } | On { .. } | Midpoint(..) | Foot(..) | Intersect { .. } | Centroid(..) | Circumcenter(..) | Orthocenter(..) | Incenter(..) => {
            Sort::Point
        }
        Line(..) | Perpendicular { .. } | Parallel { .. } | Bisector(..) | AngleBisector(..) | Tangent { .. } => Sort::Line,
        Circle { .. } | CircleR { .. } | Circumcircle(..) | Incircle(..) => Sort::Circle,
        Arc { .. } => Sort::Arc,
        Polygon(_) => Sort::Polygon,
        Reflect { .. } | Rotate { .. } | Translate { .. } => first.unwrap_or(Sort::Point),
        Angle(..) => Sort::Angle,
        Length(..) | Area(_) | Calc { .. } => Sort::Number,
        Locus { .. } => Sort::Curve,
        Mark { .. } => Sort::Mark,
    }
}

/// Whether input `i` of `k` may be of sort `s` (with `n` inputs in all).
fn accepts<R>(k: &Kind<R>, i: usize, n: usize, s: Sort) -> bool {
    use Kind::*;
    let pt = s == Sort::Point;
    let line_or_circle = matches!(s, Sort::Line | Sort::Circle);
    match k {
        Point { .. } => false,
        On { .. } => matches!(s, Sort::Line | Sort::Circle | Sort::Arc),
        Foot(..) => {
            if i == 0 {
                pt
            } else {
                s == Sort::Line
            }
        }
        Intersect { .. } => line_or_circle,
        Perpendicular { .. } | Parallel { .. } => {
            if i == 0 {
                s == Sort::Line
            } else {
                pt
            }
        }
        Tangent { .. } => {
            if i == 0 {
                s == Sort::Circle
            } else {
                pt
            }
        }
        Reflect { .. } => {
            if i == 0 {
                transformable(s)
            } else {
                pt || s == Sort::Line
            }
        }
        Rotate { .. } | Translate { .. } => {
            if i == 0 {
                transformable(s)
            } else {
                pt
            }
        }
        Length(..) => {
            if n == 1 {
                s == Sort::Line
            } else {
                pt
            }
        }
        Area(_) => matches!(s, Sort::Polygon | Sort::Circle),
        Calc { .. } => matches!(s, Sort::Number | Sort::Angle),
        Locus { .. } => pt,
        Mark { .. } => {
            if n == 1 {
                s == Sort::Line
            } else {
                pt
            }
        }
        _ => pt,
    }
}

fn transformable(s: Sort) -> bool {
    matches!(s, Sort::Point | Sort::Line | Sort::Circle | Sort::Arc | Sort::Polygon | Sort::Angle | Sort::Mark)
}

impl Construction {
    /// Resolve, check and order `defs`. Names are unique; inputs must exist and be of the right sort; there are no
    /// cycles; a locus's driver is a free point (`x`, `y`) or a point on an object (`t`).
    pub fn build(defs: &[Def]) -> Result<Construction, BuildError> {
        if defs.len() > MAX_OBJECTS {
            return Err(err("", format!("at most {MAX_OBJECTS} objects")));
        }
        let mut given: HashMap<&str, usize> = HashMap::new();
        for (i, d) in defs.iter().enumerate() {
            if d.id.is_empty() || d.id.len() > 64 {
                return Err(err(&d.id, "a name of 1 to 64 characters"));
            }
            if given.insert(d.id.as_str(), i).is_some() {
                return Err(err(&d.id, "two objects have this name"));
            }
        }
        // inputs by index into `defs`
        let mut deps: Vec<Vec<usize>> = Vec::with_capacity(defs.len());
        for d in defs {
            let ins = d.kind.inputs();
            let mut v = Vec::with_capacity(ins.len());
            for name in &ins {
                let j = *given.get(name.as_str()).ok_or_else(|| err(&d.id, format!("no object {name:?}")))?;
                v.push(j);
            }
            if let Kind::Polygon(p) = &d.kind
                && !(3..=MAX_POLYGON).contains(&p.len())
            {
                return Err(err(&d.id, format!("a polygon has 3 to {MAX_POLYGON} points")));
            }
            deps.push(v);
        }
        // depth-first topological order (iterative: no recursion on untrusted depth)
        let n = defs.len();
        let mut state = vec![0u8; n]; // 0 new, 1 on the stack, 2 done
        let mut order: Vec<usize> = Vec::with_capacity(n);
        for root in 0..n {
            if state[root] != 0 {
                continue;
            }
            let mut stack: Vec<(usize, usize)> = vec![(root, 0)];
            state[root] = 1;
            while let Some(top) = stack.last_mut() {
                let v = top.0;
                if let Some(&w) = deps[v].get(top.1) {
                    top.1 += 1;
                    match state[w] {
                        0 => {
                            state[w] = 1;
                            stack.push((w, 0));
                        }
                        1 => return Err(err(&defs[w].id, "it is built from itself (a cycle)")),
                        _ => {}
                    }
                } else {
                    state[v] = 2;
                    order.push(v);
                    stack.pop();
                }
            }
        }
        let mut place = vec![0usize; n];
        for (k, &i) in order.iter().enumerate() {
            place[i] = k;
        }
        let mut c = Construction { ids: vec![], kinds: vec![], sorts: vec![], index: HashMap::new() };
        for &i in &order {
            let d = &defs[i];
            let ins: Vec<usize> = deps[i].iter().map(|&j| place[j]).collect();
            let sorts: Vec<Sort> = ins.iter().map(|&j| c.sorts[j]).collect();
            for (k, s) in sorts.iter().enumerate() {
                if !accepts(&d.kind, k, sorts.len(), *s) {
                    return Err(err(&d.id, format!("{} can't be built from a {} ({})", d.kind.name(), s.name(), defs[deps[i][k]].id)));
                }
            }
            let mut it = ins.iter();
            let kind = d.kind.map(&mut |_| it.next().copied().unwrap_or(0));
            if let Kind::Locus { driver, param, .. } = &kind {
                let ok = matches!(
                    (&c.kinds[*driver], param),
                    (Kind::Point { .. }, Param::X | Param::Y)
                        | (Kind::On { .. } | Kind::Translate { .. }, Param::T)
                        | (Kind::Rotate { .. }, Param::Angle)
                );
                if !ok {
                    return Err(err(&d.id, "a locus runs over a free point's x or y, a point on an object's t"));
                }
            }
            let sort = sort_of(&kind, sorts.first().copied());
            c.index.insert(d.id.clone(), c.ids.len());
            c.ids.push(d.id.clone());
            c.kinds.push(kind);
            c.sorts.push(sort);
        }
        Ok(c)
    }

    pub fn len(&self) -> usize {
        self.ids.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    /// The objects' names, in evaluation order.
    pub fn ids(&self) -> &[String] {
        &self.ids
    }

    /// Where `id` is in evaluation order.
    pub fn index(&self, id: &str) -> Option<usize> {
        self.index.get(id).copied()
    }

    pub fn kind(&self, i: usize) -> Option<&Kind<usize>> {
        self.kinds.get(i)
    }

    pub fn sort(&self, i: usize) -> Option<Sort> {
        self.sorts.get(i).copied()
    }

    /// Every object's value, in evaluation order.
    pub fn eval(&self) -> Vec<Val> {
        let mut vals = Vec::with_capacity(self.kinds.len());
        for i in 0..self.kinds.len() {
            let v = self.value(i, &vals);
            vals.push(v);
        }
        vals
    }

    /// The value of object `i` from the values before it.
    fn value(&self, i: usize, vals: &[Val]) -> Val {
        match self.kinds.get(i) {
            Some(Kind::Locus { point, driver, param, from, to, n, trace }) => self.locus(vals, *point, *driver, *param, [*from, *to], *n, *trace),
            Some(k) => eval_kind(k, vals),
            None => Val::None,
        }
    }

    /// A locus: the point's positions as the driver's number runs over the range.
    #[allow(clippy::too_many_arguments)]
    fn locus(&self, vals: &[Val], point: usize, driver: usize, param: Param, range: [f64; 2], n: usize, trace: bool) -> Val {
        let [from, to] = range;
        if !(from.is_finite() && to.is_finite()) || point <= driver {
            return Val::Curve(vec![]);
        }
        let n = n.clamp(2, MAX_SAMPLES);
        let now = match (self.kinds.get(driver), param) {
            (Some(Kind::Point { x, .. }), Param::X) => *x,
            (Some(Kind::Point { y, .. }), Param::Y) => *y,
            (Some(Kind::On { t, .. } | Kind::Translate { t, .. }), Param::T) => *t,
            (Some(Kind::Rotate { angle, .. }), Param::Angle) => *angle,
            _ => return Val::Curve(vec![]),
        };
        let stop = if trace { now.clamp(from.min(to), from.max(to)) } else { to };
        let share = if (to - from).abs() > 0.0 { ((stop - from) / (to - from)).abs() } else { 0.0 };
        let samples = ((n as f64 * share).ceil() as usize).max(2).min(n);
        if share <= 0.0 {
            return Val::Curve(vec![]);
        }
        // the objects between the driver and the point that depend on the driver and that the point depends on
        let mut affected = vec![false; point + 1];
        affected[driver] = true;
        for j in driver + 1..=point {
            affected[j] = self.kinds[j].inputs().iter().any(|&k| k < affected.len() && affected[k]);
        }
        let mut needed = vec![false; point + 1];
        needed[point] = true;
        for j in (driver..=point).rev() {
            if needed[j] {
                for k in self.kinds[j].inputs() {
                    if k <= point {
                        needed[k] = true;
                    }
                }
            }
        }
        let work: Vec<usize> = (driver + 1..=point).filter(|&j| affected[j] && needed[j]).collect();
        let mut scratch: Vec<Val> = vals[..=point.min(vals.len().saturating_sub(1))].to_vec();
        if scratch.len() <= point {
            return Val::Curve(vec![]);
        }
        let mut runs: Vec<Vec<P>> = vec![];
        let mut run: Vec<P> = vec![];
        for s in 0..samples {
            let u = from + (stop - from) * s as f64 / (samples - 1) as f64;
            let mut k = self.kinds[driver].clone();
            match (&mut k, param) {
                (Kind::Point { x, .. }, Param::X) => *x = u,
                (Kind::Point { y, .. }, Param::Y) => *y = u,
                (Kind::On { t, .. } | Kind::Translate { t, .. }, Param::T) => *t = u,
                (Kind::Rotate { angle, .. }, Param::Angle) => *angle = u,
                _ => {}
            }
            scratch[driver] = eval_kind(&k, &scratch[..driver]);
            for &j in &work {
                scratch[j] = eval_kind(&self.kinds[j], &scratch[..j]);
            }
            match scratch[point].point().filter(|p| p[0].is_finite() && p[1].is_finite()) {
                Some(p) => run.push(p),
                None => {
                    if run.len() > 1 {
                        runs.push(std::mem::take(&mut run));
                    }
                    run.clear();
                }
            }
        }
        if run.len() > 1 {
            runs.push(run);
        }
        Val::Curve(runs)
    }

    /// Set a number of a free object (a point's `x`/`y`, an on-point's or translation's `t`, a rotation's `angle`).
    /// False when the object has no such number.
    pub fn set(&mut self, i: usize, param: Param, v: f64) -> bool {
        match (self.kinds.get_mut(i), param) {
            (Some(Kind::Point { x, .. }), Param::X) => *x = v,
            (Some(Kind::Point { y, .. }), Param::Y) => *y = v,
            (Some(Kind::On { t, .. } | Kind::Translate { t, .. }), Param::T) => *t = v,
            (Some(Kind::Rotate { angle, .. }), Param::Angle) => *angle = v,
            _ => return false,
        }
        true
    }
}

// ---------------------------------------------------------------- the geometry

fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1]]
}

fn add(a: P, b: P) -> P {
    [a[0] + b[0], a[1] + b[1]]
}

fn mul(a: P, k: f64) -> P {
    [a[0] * k, a[1] * k]
}

fn dot(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

fn cross(a: P, b: P) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

fn norm(a: P) -> f64 {
    a[0].hypot(a[1])
}

fn finite(p: P) -> bool {
    p[0].is_finite() && p[1].is_finite()
}

fn pt(vals: &[Val], i: usize) -> Option<P> {
    vals.get(i)?.point()
}

fn line(vals: &[Val], i: usize) -> Option<(P, P, Extent)> {
    match vals.get(i)? {
        Val::Line { p, q, extent } if norm(sub(*q, *p)) > 0.0 => Some((*p, *q, *extent)),
        _ => None,
    }
}

fn circle(vals: &[Val], i: usize) -> Option<(P, f64)> {
    match vals.get(i)? {
        Val::Circle { c, r, .. } | Val::Arc { c, r, .. } => Some((*c, *r)),
        _ => None,
    }
}

fn num(vals: &[Val], i: usize) -> Option<f64> {
    vals.get(i)?.number()
}

fn ok_point(p: P) -> Val {
    if finite(p) { Val::Point(p) } else { Val::None }
}

/// The circumcentre and circumradius (none for collinear points).
pub fn circum(a: P, b: P, c: P) -> Option<(P, f64)> {
    let d = 2.0 * (a[0] * (b[1] - c[1]) + b[0] * (c[1] - a[1]) + c[0] * (a[1] - b[1]));
    let scale = norm(sub(b, a)).max(norm(sub(c, a))).max(1e-300);
    if d.abs() < 1e-12 * scale * scale {
        return None;
    }
    let (sa, sb, sc) = (dot(a, a), dot(b, b), dot(c, c));
    let o = [(sa * (b[1] - c[1]) + sb * (c[1] - a[1]) + sc * (a[1] - b[1])) / d, (sa * (c[0] - b[0]) + sb * (a[0] - c[0]) + sc * (b[0] - a[0])) / d];
    finite(o).then(|| (o, norm(sub(a, o))))
}

/// The incentre and inradius (none for collinear points).
pub fn incircle(a: P, b: P, c: P) -> Option<(P, f64)> {
    let (la, lb, lc) = (norm(sub(b, c)), norm(sub(c, a)), norm(sub(a, b)));
    let s = la + lb + lc;
    let area = cross(sub(b, a), sub(c, a)).abs() / 2.0;
    if s <= 0.0 || area <= 1e-12 * s * s {
        return None;
    }
    let o = [(la * a[0] + lb * b[0] + lc * c[0]) / s, (la * a[1] + lb * b[1] + lc * c[1]) / s];
    finite(o).then_some((o, 2.0 * area / s))
}

/// The intersections of two lines or circles, in the order of the module docs (empty: they don't meet).
pub fn meet(a: &Val, b: &Val) -> Vec<P> {
    let as_line = |v: &Val| match v {
        Val::Line { p, q, .. } if norm(sub(*q, *p)) > 0.0 => Some((*p, *q)),
        _ => None,
    };
    let as_circle = |v: &Val| match v {
        Val::Circle { c, r, .. } | Val::Arc { c, r, .. } if *r > 0.0 => Some((*c, *r)),
        _ => None,
    };
    match (as_line(a), as_line(b), as_circle(a), as_circle(b)) {
        (Some((p, q)), Some((r, s)), _, _) => {
            let (d1, d2) = (sub(q, p), sub(s, r));
            let den = cross(d1, d2);
            if den.abs() <= 1e-12 * norm(d1) * norm(d2) {
                return vec![];
            }
            let t = cross(sub(r, p), d2) / den;
            let x = add(p, mul(d1, t));
            if finite(x) { vec![x] } else { vec![] }
        }
        (_, _, Some((c1, r1)), Some((c2, r2))) => {
            let d = norm(sub(c2, c1));
            if d < 1e-12 * r1.max(r2) {
                return vec![];
            }
            let x = (d * d + r1 * r1 - r2 * r2) / (2.0 * d);
            let h2 = r1 * r1 - x * x;
            let tol = TANGENT_TOL * r1.max(r2).powi(2);
            if h2 < -tol {
                return vec![];
            }
            let h = h2.max(0.0).sqrt();
            let u = mul(sub(c2, c1), 1.0 / d);
            let m = add(c1, mul(u, x));
            let nrm = [-u[1], u[0]];
            // left of c1 → c2 first, so the labels stay put as the figure moves
            vec![add(m, mul(nrm, h)), sub(m, mul(nrm, h))]
        }
        (Some((p, q)), None, None, Some((c, r))) | (None, Some((p, q)), Some((c, r)), None) => {
            let d = sub(q, p);
            let f = sub(p, c);
            let (qa, qb, qc) = (dot(d, d), 2.0 * dot(f, d), dot(f, f) - r * r);
            if qa < 1e-300 {
                return vec![];
            }
            // the discriminant over 4a² is (distance² from the centre to the line) short of r²
            let disc = qb * qb - 4.0 * qa * qc;
            let tol = TANGENT_TOL * r * r * 4.0 * qa;
            if disc < -tol {
                return vec![];
            }
            let s = disc.max(0.0).sqrt();
            // in the line's direction
            vec![add(p, mul(d, (-qb - s) / (2.0 * qa))), add(p, mul(d, (-qb + s) / (2.0 * qa)))]
        }
        _ => vec![],
    }
}

/// `p` reflected in the line through `a` and `b`.
fn reflect_line(p: P, a: P, b: P) -> P {
    let d = sub(b, a);
    let k = dot(sub(p, a), d) / dot(d, d);
    let f = add(a, mul(d, k));
    sub(mul(f, 2.0), p)
}

/// A point transform applied to a value (angles in the plane follow with it: `turn` is how much directions turn,
/// `flip` whether orientation reverses).
fn transform(v: &Val, f: &dyn Fn(P) -> P, turn: f64, flip: bool) -> Val {
    let ang = |a: f64| if flip { turn - a } else { a + turn };
    match v {
        Val::Point(p) => ok_point(f(*p)),
        Val::Line { p, q, extent } => Val::Line { p: f(*p), q: f(*q), extent: *extent },
        Val::Circle { c, r, start } => Val::Circle { c: f(*c), r: *r, start: ang(*start) },
        Val::Arc { c, r, a0, a1 } => {
            // a reflection runs the arc the other way: swap its ends
            let (b0, b1) = if flip { (ang(*a1), ang(*a0)) } else { (ang(*a0), ang(*a1)) };
            let span = (b1 - b0).rem_euclid(std::f64::consts::TAU);
            let span = if span == 0.0 && (a1 - a0) > 0.0 { a1 - a0 } else { span };
            Val::Arc { c: f(*c), r: *r, a0: b0, a1: b0 + span }
        }
        Val::Polygon(ps) => Val::Polygon(ps.iter().map(|p| f(*p)).collect()),
        Val::Angle { a, v, b, deg } => {
            if flip {
                Val::Angle { a: f(*b), v: f(*v), b: f(*a), deg: *deg }
            } else {
                Val::Angle { a: f(*a), v: f(*v), b: f(*b), deg: *deg }
            }
        }
        Val::Mark { p, q, n, parallel } => Val::Mark { p: f(*p), q: f(*q), n: *n, parallel: *parallel },
        _ => Val::None,
    }
}

fn angle_val(a: P, v: P, b: P) -> Val {
    let (u, w) = (sub(a, v), sub(b, v));
    let (lu, lw) = (norm(u), norm(w));
    if lu <= 0.0 || lw <= 0.0 || !finite(a) || !finite(b) || !finite(v) {
        return Val::None;
    }
    let deg = cross(u, w).abs().atan2(dot(u, w)).to_degrees();
    Val::Angle { a, v, b, deg }
}

fn eval_kind(k: &Kind<usize>, vals: &[Val]) -> Val {
    use Kind::*;
    let r = (|| -> Option<Val> {
        Some(match k {
            Point { x, y } => ok_point([*x, *y]),
            On { of, t } => match vals.get(*of)? {
                Val::Circle { c, r, .. } => Val::Point([c[0] + r * t.cos(), c[1] + r * t.sin()]),
                Val::Arc { c, r, a0, a1 } => {
                    let a = a0 + (a1 - a0) * t;
                    Val::Point([c[0] + r * a.cos(), c[1] + r * a.sin()])
                }
                Val::Line { p, q, .. } => ok_point(add(*p, mul(sub(*q, *p), *t))),
                _ => return None,
            },
            Midpoint(a, b) => ok_point(mul(add(pt(vals, *a)?, pt(vals, *b)?), 0.5)),
            Foot(q, l) => {
                let (p, r, _) = line(vals, *l)?;
                let d = sub(r, p);
                ok_point(add(p, mul(d, dot(sub(pt(vals, *q)?, p), d) / dot(d, d))))
            }
            Intersect { a, b, which } => {
                let pts = meet(vals.get(*a)?, vals.get(*b)?);
                let p = pts.get((*which).min(pts.len().max(1) - 1))?;
                ok_point(*p)
            }
            Centroid(a, b, c) => ok_point(mul(add(add(pt(vals, *a)?, pt(vals, *b)?), pt(vals, *c)?), 1.0 / 3.0)),
            Circumcenter(a, b, c) => ok_point(circum(pt(vals, *a)?, pt(vals, *b)?, pt(vals, *c)?)?.0),
            Orthocenter(a, b, c) => {
                let (pa, pb, pc) = (pt(vals, *a)?, pt(vals, *b)?, pt(vals, *c)?);
                let (o, _) = circum(pa, pb, pc)?;
                ok_point(sub(add(add(pa, pb), pc), mul(o, 2.0)))
            }
            Incenter(a, b, c) => ok_point(incircle(pt(vals, *a)?, pt(vals, *b)?, pt(vals, *c)?)?.0),
            Line(a, b, extent) => {
                let (p, q) = (pt(vals, *a)?, pt(vals, *b)?);
                if norm(sub(q, p)) <= 0.0 {
                    return None;
                }
                Val::Line { p, q, extent: *extent }
            }
            Perpendicular { line: l, through } => {
                let (p, q, _) = line(vals, *l)?;
                let d = sub(q, p);
                let o = pt(vals, *through)?;
                Val::Line { p: o, q: add(o, [-d[1], d[0]]), extent: Extent::Line }
            }
            Parallel { line: l, through } => {
                let (p, q, _) = line(vals, *l)?;
                let o = pt(vals, *through)?;
                Val::Line { p: o, q: add(o, sub(q, p)), extent: Extent::Line }
            }
            Bisector(a, b) => {
                let (pa, pb) = (pt(vals, *a)?, pt(vals, *b)?);
                let d = sub(pb, pa);
                if norm(d) <= 0.0 {
                    return None;
                }
                let m = mul(add(pa, pb), 0.5);
                Val::Line { p: m, q: add(m, [-d[1], d[0]]), extent: Extent::Line }
            }
            AngleBisector(a, v, b) => {
                let (pa, o, pb) = (pt(vals, *a)?, pt(vals, *v)?, pt(vals, *b)?);
                let (u, w) = (sub(pa, o), sub(pb, o));
                let (lu, lw) = (norm(u), norm(w));
                if lu <= 0.0 || lw <= 0.0 {
                    return None;
                }
                let mut d = add(mul(u, 1.0 / lu), mul(w, 1.0 / lw));
                if norm(d) < 1e-12 {
                    // a straight angle: the bisector is perpendicular, on the counter-clockwise side of v a
                    d = [-u[1] / lu, u[0] / lu];
                }
                Val::Line { p: o, q: add(o, d), extent: Extent::Ray }
            }
            Tangent { circle: ci, from, which } => {
                let (c, r) = circle(vals, *ci)?;
                let p = pt(vals, *from)?;
                let d = norm(sub(p, c));
                let tol = TANGENT_TOL.sqrt() * r;
                if r <= 0.0 || d < r - tol {
                    return None;
                }
                let phi = (p[1] - c[1]).atan2(p[0] - c[0]);
                if d <= r + tol {
                    // on the circle: the tangent there
                    let u = mul(sub(p, c), 1.0 / d.max(1e-300));
                    let sign = if *which == 0 { 1.0 } else { -1.0 };
                    return Some(Val::Line { p, q: add(p, mul([-u[1], u[0]], sign * r)), extent: Extent::Line });
                }
                let alpha = (r / d).clamp(-1.0, 1.0).acos();
                let a = if *which == 0 { phi + alpha } else { phi - alpha };
                let touch = [c[0] + r * a.cos(), c[1] + r * a.sin()];
                Val::Line { p, q: touch, extent: Extent::Line }
            }
            Circle { center, through } => {
                let (c, p) = (pt(vals, *center)?, pt(vals, *through)?);
                let r = norm(sub(p, c));
                Val::Circle { c, r, start: (p[1] - c[1]).atan2(p[0] - c[0]) }
            }
            CircleR { center, r } => {
                if !(r.is_finite() && *r >= 0.0) {
                    return None;
                }
                Val::Circle { c: pt(vals, *center)?, r: *r, start: 0.0 }
            }
            Circumcircle(a, b, c) => {
                let pa = pt(vals, *a)?;
                let (o, r) = circum(pa, pt(vals, *b)?, pt(vals, *c)?)?;
                Val::Circle { c: o, r, start: (pa[1] - o[1]).atan2(pa[0] - o[0]) }
            }
            Incircle(a, b, c) => {
                let (o, r) = incircle(pt(vals, *a)?, pt(vals, *b)?, pt(vals, *c)?)?;
                Val::Circle { c: o, r, start: -std::f64::consts::FRAC_PI_2 }
            }
            Arc { center, from, to } => {
                let (c, p, q) = (pt(vals, *center)?, pt(vals, *from)?, pt(vals, *to)?);
                let r = norm(sub(p, c));
                let a0 = (p[1] - c[1]).atan2(p[0] - c[0]);
                let a1 = (q[1] - c[1]).atan2(q[0] - c[0]);
                let span = (a1 - a0).rem_euclid(std::f64::consts::TAU);
                Val::Arc { c, r, a0, a1: a0 + span }
            }
            Polygon(v) => Val::Polygon(v.iter().map(|&i| pt(vals, i)).collect::<Option<Vec<_>>>()?),
            Reflect { obj, mirror } => {
                let v = vals.get(*obj)?;
                if let Some(m) = pt(vals, *mirror) {
                    transform(v, &|p| sub(mul(m, 2.0), p), std::f64::consts::PI, false)
                } else {
                    let (a, b, _) = line(vals, *mirror)?;
                    let th = (b[1] - a[1]).atan2(b[0] - a[0]);
                    transform(v, &|p| reflect_line(p, a, b), 2.0 * th, true)
                }
            }
            Rotate { obj, center, angle } => {
                let o = pt(vals, *center)?;
                let th = angle.to_radians();
                if !th.is_finite() {
                    return None;
                }
                let (s, co) = th.sin_cos();
                let f = move |p: P| {
                    let d = sub(p, o);
                    [o[0] + co * d[0] - s * d[1], o[1] + s * d[0] + co * d[1]]
                };
                transform(vals.get(*obj)?, &f, th, false)
            }
            Translate { obj, from, to, t } => {
                let d = mul(sub(pt(vals, *to)?, pt(vals, *from)?), *t);
                if !finite(d) {
                    return None;
                }
                transform(vals.get(*obj)?, &move |p| add(p, d), 0.0, false)
            }
            Angle(a, v, b) => angle_val(pt(vals, *a)?, pt(vals, *v)?, pt(vals, *b)?),
            Length(a, b) => match b {
                Some(b) => Val::Number(norm(sub(pt(vals, *b)?, pt(vals, *a)?))),
                None => {
                    let (p, q, _) = line(vals, *a)?;
                    Val::Number(norm(sub(q, p)))
                }
            },
            Area(a) => match vals.get(*a)? {
                Val::Polygon(ps) => {
                    let mut s = 0.0;
                    for (i, p) in ps.iter().enumerate() {
                        let q = ps[(i + 1) % ps.len()];
                        s += cross(*p, q);
                    }
                    Val::Number(s.abs() / 2.0)
                }
                Val::Circle { r, .. } => Val::Number(std::f64::consts::PI * r * r),
                _ => return None,
            },
            Calc { program, args } => {
                let xs: Vec<C> = args.iter().map(|&i| num(vals, i).map(|x| c(x, 0.0))).collect::<Option<_>>()?;
                let z = program.eval(c(0.0, 0.0), &xs);
                if !z.re.is_finite() {
                    return None;
                }
                Val::Number(z.re)
            }
            // evaluated by the construction (it needs the objects between)
            Locus { .. } => Val::Curve(vec![]),
            Mark { of, to, n, parallel } => {
                let (p, q) = match to {
                    Some(b) => (pt(vals, *of)?, pt(vals, *b)?),
                    None => {
                        let (p, q, _) = line(vals, *of)?;
                        (p, q)
                    }
                };
                Val::Mark { p, q, n: (*n).clamp(1, 6), parallel: *parallel }
            }
        })
    })();
    r.unwrap_or(Val::None)
}

#[cfg(test)]
mod tests;
