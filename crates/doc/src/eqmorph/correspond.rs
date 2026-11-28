//! Which glyph of one equation becomes which glyph of the next: [`correspond`].
//!
//! The two sources are typeset with their structure ([`Spanned`]), so the matching works at three levels, most
//! specific first:
//!
//! 1. **Marks.** `\morphid{name}{…}` around parts of both sources, and `hints` (`{a: "text of A", b: "text of
//!    B"}`), pair those parts with each other. `\cancel{…}` in the first source (or `cancel: ["text"]`) marks parts
//!    that are struck out and leave.
//! 2. **Terms.** The additive terms of each side of each relation are paired by their normalised text: first on the
//!    same side, in order (a longest common subsequence), then across sides. A term that changes side is
//!    *transposed*: its sign flips, so a `+` becomes a `−` (an outline morph) and travels with it over the
//!    relation. Inside a pair of terms, glyphs pair in order.
//! 3. **Glyphs.** What is left pairs as the figure package's morphs pair glyphs: a longest common subsequence of
//!    glyph classes (glyphs of the same symbol, by their atom's text or, failing that, by outline up to size), then
//!    the same symbol out of order, a slash with a fraction bar, and with `copies` (off by default) copies (a glyph
//!    that appears more often in one equation splits from, or merges into, one of the same symbol). The rest fades.
//!    A leftover pairs with the same symbol only where that is no guess ([`Leftovers::related`]): the symbol is in
//!    both equations as often, or the two glyphs are near each other, or they belong together (their bases or
//!    structures became each other, or their terms did and they have the same role and place). Otherwise a `1` of
//!    one factor would fly into an unrelated term; it fades out and the other fades in.
//!
//! The **carry** is the share of glyphs that keep their order (the longest common subsequence of classes over the
//! longer equation), or the share of variables both equations have (of all they have), whichever is larger: a
//! rewrite of a short equation (`4x \le 12` into `x \le 3`) keeps few glyphs in order but all its variables. Below
//! [`CARRY_MIN`], without marks, the two are different statements and the step is a replacement: the old one lifts
//! away and the new one rises in.

use std::collections::HashMap;

use serde::Serialize;
use splinx_geom::{BezPath, PathEl, Point, Rect};

use super::parse::Role;
use super::{GlyphKind, Spanned};

/// Below this carry (without marks) a step is a replacement rather than a rewrite.
pub const CARRY_MIN: f64 = 0.5;
/// The arc, in degrees, of a glyph that travels [`AUTO_REACH`] em or more (shorter trips arc less).
pub const AUTO_ARC: f64 = 90.0;
/// The most a term that changes side arcs, degrees (a short hop arcs this much to rise high enough).
pub const TRANSPOSE_ARC: f64 = 220.0;
/// How high above (or below) its line a travelling glyph passes, em.
pub const CLEAR: f64 = 1.3;
/// Glyphs that move farther than this, em, travel ([`Pair::travel`]).
pub const TRAVEL: f64 = 2.2;
pub const AUTO_REACH: f64 = 3.0;
/// One em in typeset space (outlines are typeset at 10 pt).
const EM: f64 = 10.0;
/// Most glyphs per equation that are matched (more fade).
pub const MAX_GLYPHS: usize = 2000;

/// What a glyph does in a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Motion {
    /// The same symbol, moved (and resized).
    Move,
    /// One outline becoming another (`+` into `−`, a slash into a fraction bar).
    Morph,
    /// A copy flying out of a glyph that stays (an expansion).
    Split,
    /// A glyph flying into another that stays, and going (terms collected).
    Merge,
    /// Leaving or arriving where it stands.
    FadeOut,
    FadeIn,
    /// Struck out and leaving (`\cancel`).
    Cancel,
}

impl Motion {
    pub fn id(self) -> &'static str {
        match self {
            Motion::Move => "move",
            Motion::Morph => "morph",
            Motion::Split => "split",
            Motion::Merge => "merge",
            Motion::FadeOut => "fadeOut",
            Motion::FadeIn => "fadeIn",
            Motion::Cancel => "cancel",
        }
    }
}

/// Why two glyphs were paired.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Reason {
    Hint,
    Tag,
    Term,
    Sign,
    Order,
    Symbol,
    Fold,
    Copy,
    None,
}

impl Reason {
    pub fn id(self) -> &'static str {
        match self {
            Reason::Hint => "hint",
            Reason::Tag => "tag",
            Reason::Term => "term",
            Reason::Sign => "sign",
            Reason::Order => "order",
            Reason::Symbol => "symbol",
            Reason::Fold => "fold",
            Reason::Copy => "copy",
            Reason::None => "none",
        }
    }
}

/// One glyph's part in a step: from glyph `a` of the first equation to glyph `b` of the second (one of them alone
/// for fades and cancels).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Pair {
    pub a: Option<u32>,
    pub b: Option<u32>,
    pub motion: Motion,
    pub reason: Reason,
    /// The arc it travels, in degrees (positive: over the top when moving right, under when moving left).
    pub arc: f64,
    /// Its term moved across a relation.
    pub transposed: bool,
    /// It travels far (a transposed term, or more than [`TRAVEL`] em): it arcs clear of the line, starts at once and
    /// lands last, while what stays on the line makes room.
    pub travel: bool,
    /// How high a travelling glyph passes, in [`CLEAR`] (1, more when another traveller crosses its way).
    pub lift: f64,
    /// When it starts within the step, 0–1 (left to right in the second equation).
    pub order: f64,
    /// For cancels: which `\cancel{…}` (each is struck as one).
    pub group: Option<u16>,
}

/// A text pairing hint: the part of the first source that becomes the part of the second. `na` and `nb` say which
/// occurrence of the text is meant (1: the first, the default). A hint with an empty side makes the other side fade:
/// `{a: "x", b: ""}` fades that x out, `{a: "", b: "y"}` fades that y in.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, serde::Deserialize)]
pub struct Hint {
    pub a: String,
    pub b: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub na: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nb: Option<u32>,
}

/// How two equations correspond ([`correspond`]).
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Correspondence {
    pub pairs: Vec<Pair>,
    /// The share of glyphs that keep their order (none: too few glyphs to say).
    pub carry: Option<f64>,
    /// The step is shown as one statement replacing another.
    pub replace: bool,
    pub advice: Option<String>,
}

impl Correspondence {
    /// How many pairs have each motion.
    pub fn counts(&self) -> HashMap<Motion, usize> {
        let mut m = HashMap::new();
        for p in &self.pairs {
            *m.entry(p.motion).or_insert(0) += 1;
        }
        m
    }
}

/// Options of a match.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MatchOptions<'a> {
    pub hints: &'a [Hint],
    /// Parts of the first source to strike out (besides its `\cancel{…}`).
    pub cancel: &'a [String],
    /// Pair leftover glyphs with copies of the same symbol (off by default).
    pub copies: bool,
    /// Never replace, whatever the carry.
    pub force: bool,
    /// Always replace: one statement giving way to the next.
    pub replace: bool,
}

// ---------------------------------------------------------------- outline signatures

/// Points per subpath of a signature.
const SIG_N: usize = 32;

/// A glyph's outline normalised to unit size: what glyphs of the same symbol share at any size.
#[derive(Clone, Debug, PartialEq)]
pub struct Signature {
    aspect: (f64, f64),
    rings: Vec<[Point; SIG_N]>,
}

/// Subpaths of `els` as point rings (each segment sampled 8 times).
fn rings(els: &[PathEl]) -> Vec<Vec<Point>> {
    let mut out: Vec<Vec<Point>> = vec![];
    let mut cur: Vec<Point> = vec![];
    let mut last = Point::ZERO;
    let mut start = Point::ZERO;
    for el in els {
        match *el {
            PathEl::MoveTo(p) => {
                if cur.len() > 1 {
                    out.push(std::mem::take(&mut cur));
                }
                cur.clear();
                cur.push(p);
                last = p;
                start = p;
            }
            PathEl::LineTo(p) => {
                for k in 1..=8 {
                    cur.push(last.lerp(p, f64::from(k) / 8.0));
                }
                last = p;
            }
            PathEl::QuadTo(c, p) => {
                for k in 1..=8 {
                    let t = f64::from(k) / 8.0;
                    let a = last.lerp(c, t);
                    let b = c.lerp(p, t);
                    cur.push(a.lerp(b, t));
                }
                last = p;
            }
            PathEl::CurveTo(c1, c2, p) => {
                for k in 1..=8 {
                    let t = f64::from(k) / 8.0;
                    let mt = 1.0 - t;
                    let x = mt * mt * mt * last.x + 3.0 * mt * mt * t * c1.x + 3.0 * mt * t * t * c2.x + t * t * t * p.x;
                    let y = mt * mt * mt * last.y + 3.0 * mt * mt * t * c1.y + 3.0 * mt * t * t * c2.y + t * t * t * p.y;
                    cur.push(Point::new(x, y));
                }
                last = p;
            }
            PathEl::ClosePath => {
                if last != start {
                    for k in 1..=8 {
                        cur.push(last.lerp(start, f64::from(k) / 8.0));
                    }
                }
                last = start;
            }
        }
    }
    if cur.len() > 1 {
        out.push(cur);
    }
    out
}

fn area(p: &[Point]) -> f64 {
    let n = p.len();
    (0..n).map(|i| p[i].x * p[(i + 1) % n].y - p[(i + 1) % n].x * p[i].y).sum::<f64>() / 2.0
}

fn centroid(p: &[Point]) -> Point {
    let n = p.len().max(1) as f64;
    let (x, y) = p.iter().fold((0.0, 0.0), |(x, y), q| (x + q.x, y + q.y));
    Point::new(x / n, y / n)
}

/// A closed ring resampled to [`SIG_N`] points evenly spaced along it.
fn resample(p: &[Point]) -> [Point; SIG_N] {
    let mut out = [Point::ZERO; SIG_N];
    if p.is_empty() {
        return out;
    }
    let n = p.len();
    let mut cum = Vec::with_capacity(n + 1);
    cum.push(0.0);
    for i in 0..n {
        let d = p[i].distance(p[(i + 1) % n]);
        cum.push(cum[i] + d);
    }
    let total = cum[n];
    if total < 1e-12 {
        return [p[0]; SIG_N];
    }
    let mut j = 0;
    for (k, o) in out.iter_mut().enumerate() {
        let s = total * k as f64 / SIG_N as f64;
        while j + 1 < n && cum[j + 1] < s {
            j += 1;
        }
        let seg = cum[j + 1] - cum[j];
        let t = if seg > 1e-12 { (s - cum[j]) / seg } else { 0.0 };
        *o = p[j].lerp(p[(j + 1) % n], t);
    }
    out
}

impl Signature {
    /// The signature of the outline `els` (the figure package's `_signature`).
    pub fn of(els: &[PathEl], bbox: Rect) -> Self {
        let size = bbox.width().max(bbox.height()).max(1e-6);
        let c = bbox.center();
        let rs = rings(els);
        let areas: Vec<f64> = rs.iter().map(|r| area(r).abs()).collect();
        let total = areas.iter().sum::<f64>().max(1e-9);
        let mut order: Vec<usize> = (0..rs.len()).collect();
        let key = |i: usize| {
            let m = centroid(&rs[i]) - c;
            ((-(areas[i] / total * 100.0).round()) as i64, (m.y * 10.0).round() as i64, (m.x * 10.0).round() as i64)
        };
        order.sort_by_key(|i| key(*i));
        let rings = order
            .iter()
            .map(|&i| {
                let pts: Vec<Point> = rs[i].iter().map(|p| Point::new((p.x - c.x) / size, (p.y - c.y) / size)).collect();
                resample(&pts)
            })
            .collect();
        Signature { aspect: (bbox.width() / size, bbox.height() / size), rings }
    }

    /// Do two signatures show the same shape (up to where each ring starts and which way it runs)?
    pub fn alike(&self, other: &Signature, tol: f64) -> bool {
        if self.rings.len() != other.rings.len() || (self.aspect.0 - other.aspect.0).abs() > 0.1 || (self.aspect.1 - other.aspect.1).abs() > 0.1 {
            return false;
        }
        self.rings.iter().zip(&other.rings).all(|(p, q)| {
            let mut best = f64::INFINITY;
            for rev in [false, true] {
                for r in 0..SIG_N {
                    let mut sum = 0.0;
                    for (i, pi) in p.iter().enumerate() {
                        let k = if rev { SIG_N - 1 - ((i + r) % SIG_N) } else { (i + r) % SIG_N };
                        sum += pi.distance(q[k]);
                        if sum > best * SIG_N as f64 {
                            break;
                        }
                    }
                    best = best.min(sum / SIG_N as f64);
                }
            }
            best <= tol
        })
    }
}

// ---------------------------------------------------------------- matching

/// Index pairs of a longest common subsequence of `x` and `y`.
pub fn lcs<T: PartialEq>(x: &[T], y: &[T]) -> Vec<(usize, usize)> {
    let (n, m) = (x.len(), y.len());
    if n == 0 || m == 0 {
        return vec![];
    }
    let w = m + 1;
    let mut l = vec![0u32; (n + 1) * w];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            l[i * w + j] = if x[i] == y[j] { l[(i + 1) * w + j + 1] + 1 } else { l[(i + 1) * w + j].max(l[i * w + j + 1]) };
        }
    }
    let (mut i, mut j, mut out) = (0, 0, vec![]);
    while i < n && j < m {
        if x[i] == y[j] {
            out.push((i, j));
            i += 1;
            j += 1;
        } else if l[(i + 1) * w + j] >= l[i * w + j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    out
}

/// Glyph classes over both equations: glyphs of the same symbol share one. A glyph that is its atom's only glyph
/// is known by the atom's text (`2` in an exponent and on the line are one symbol); others by outline up to size.
/// Rules are one class.
fn classes(a: &Spanned, b: &Spanned, sigs: &[Signature]) -> Vec<u32> {
    let all: Vec<(&Spanned, usize)> = (0..a.glyphs.len()).map(|g| (a, g)).chain((0..b.glyphs.len()).map(|g| (b, g))).collect();
    // atoms drawn by exactly one glyph
    let single = |s: &Spanned| {
        let mut n: HashMap<u32, u32> = HashMap::new();
        for at in s.atom_of.iter().flatten() {
            *n.entry(*at).or_insert(0) += 1;
        }
        n
    };
    let (na, nb) = (single(a), single(b));
    let mut by_text: HashMap<String, u32> = HashMap::new();
    let mut reps: Vec<(usize, u32)> = vec![]; // (glyph in `all`, class) shape representatives
    let mut next = 1u32;
    let mut out = vec![0u32; all.len()];
    for (k, (s, g)) in all.iter().enumerate() {
        let glyph = &s.glyphs[*g];
        if glyph.kind == GlyphKind::Rule {
            out[k] = 0;
            continue;
        }
        let counts = if std::ptr::eq(*s, a) { &na } else { &nb };
        let text = s.atom_of.get(*g).copied().flatten().filter(|i| counts.get(i) == Some(&1)).and_then(|i| {
            let at = s.parsed.atoms.get(i as usize)?;
            (!matches!(at.role, Role::Word | Role::Frac | Role::Root)).then(|| super::parse::norm(s.text(at)))
        });
        // the same outline as a representative: that class (and a text that names it joins it)
        let shape = reps.iter().find(|(r, _)| sigs[*r].alike(&sigs[k], 0.05)).map(|(_, c)| *c);
        let class = match (&text, shape) {
            (Some(t), _) if by_text.contains_key(t) => by_text[t],
            (_, Some(c)) => c,
            _ => {
                next += 1;
                reps.push((k, next));
                next
            }
        };
        if let Some(t) = text {
            by_text.entry(t).or_insert(class);
        }
        if shape.is_none() && !reps.iter().any(|(_, c)| *c == class) {
            reps.push((k, class));
        }
        out[k] = class;
    }
    out
}

/// The matching's working state.
struct M<'a> {
    a: &'a Spanned,
    b: &'a Spanned,
    ca: Vec<u32>,
    cb: Vec<u32>,
    used_a: Vec<bool>,
    used_b: Vec<bool>,
    pairs: Vec<Pair>,
}

impl M<'_> {
    fn pair(&mut self, i: usize, j: usize, reason: Reason, transposed: bool) {
        if self.used_a[i] || self.used_b[j] {
            return;
        }
        self.used_a[i] = true;
        self.used_b[j] = true;
        let motion = if self.ca[i] == self.cb[j] { Motion::Move } else { Motion::Morph };
        self.pairs.push(Pair {
            a: Some(i as u32),
            b: Some(j as u32),
            motion,
            reason,
            arc: 0.0,
            transposed,
            travel: false,
            lift: 1.0,
            order: 0.0,
            group: None,
        });
    }

    /// Pair the unused glyphs of `ga` with those of `gb`: in order by class, then the same class out of order.
    fn pair_lists(&mut self, ga: &[usize], gb: &[usize], reason: Reason, transposed: bool) {
        let ga: Vec<usize> = ga.iter().copied().filter(|i| !self.used_a[*i]).collect();
        let gb: Vec<usize> = gb.iter().copied().filter(|j| !self.used_b[*j]).collect();
        let xa: Vec<u32> = ga.iter().map(|i| self.ca[*i]).collect();
        let xb: Vec<u32> = gb.iter().map(|j| self.cb[*j]).collect();
        for (p, q) in lcs(&xa, &xb) {
            self.pair(ga[p], gb[q], reason, transposed);
        }
        for &i in &ga {
            if self.used_a[i] {
                continue;
            }
            if let Some(&j) = gb.iter().find(|j| !self.used_b[**j] && self.cb[**j] == self.ca[i]) {
                self.pair(i, j, if reason == Reason::Order { Reason::Symbol } else { reason }, transposed);
            }
        }
    }

    /// Pair the unused glyphs of `ga` with those of `gb` by symbol where `left` says it is no guess: in order, then
    /// the nearest of the same symbol.
    fn pair_related(&mut self, ga: &[usize], gb: &[usize], left: &Leftovers) {
        let ga: Vec<usize> = ga.iter().copied().filter(|i| !self.used_a[*i]).collect();
        let gb: Vec<usize> = gb.iter().copied().filter(|j| !self.used_b[*j]).collect();
        let xa: Vec<u32> = ga.iter().map(|i| self.ca[*i]).collect();
        let xb: Vec<u32> = gb.iter().map(|j| self.cb[*j]).collect();
        for (p, q) in lcs(&xa, &xb) {
            if left.related(self, ga[p], gb[q]) {
                self.pair(ga[p], gb[q], Reason::Order, false);
            }
        }
        for &i in &ga {
            if self.used_a[i] {
                continue;
            }
            let near = gb
                .iter()
                .copied()
                .filter(|j| !self.used_b[*j] && self.cb[*j] == self.ca[i] && left.related(self, i, *j))
                .min_by(|x, y| left.distance(i, *x).total_cmp(&left.distance(i, *y)));
            if let Some(j) = near {
                self.pair(i, j, Reason::Symbol, false);
            }
        }
    }

    /// Glyphs of `s` drawn by atoms whose span lies in `r`.
    fn glyphs_in(s: &Spanned, r: std::ops::Range<u32>) -> Vec<usize> {
        (0..s.glyphs.len()).filter(|g| s.atom(*g).is_some_and(|at| at.src.start >= r.start && at.src.end <= r.end)).collect()
    }

    /// Glyphs of `s` drawn by the atoms `atoms` (a range of atom indices).
    fn glyphs_of_atoms(s: &Spanned, atoms: std::ops::Range<u32>) -> Vec<usize> {
        (0..s.glyphs.len()).filter(|g| s.atom_of.get(*g).copied().flatten().is_some_and(|i| atoms.contains(&i))).collect()
    }
}

/// When two leftover glyphs of the same symbol may pair (see the module docs).
struct Leftovers<'a> {
    a: &'a Spanned,
    b: &'a Spanned,
    /// How often each class is in `a` and in `b`.
    count_a: HashMap<u32, usize>,
    count_b: HashMap<u32, usize>,
    /// `b` moved so its first relation is where `a`'s is (where a step puts it).
    shift: splinx_geom::Vec2,
}

/// Leftovers of the same symbol this near each other (em) pair whatever they belong to.
const NEAR: f64 = 1.5;

impl<'a> Leftovers<'a> {
    fn new(a: &'a Spanned, b: &'a Spanned, ca: &[u32], cb: &[u32]) -> Self {
        let count = |c: &[u32]| {
            let mut m: HashMap<u32, usize> = HashMap::new();
            for x in c {
                *m.entry(*x).or_default() += 1;
            }
            m
        };
        Self { a, b, count_a: count(ca), count_b: count(cb), shift: splinx_geom::Vec2::new(rel_shift(a, b), 0.0) }
    }

    /// How far glyph `i` of `a` is from glyph `j` of `b`, typeset space.
    fn distance(&self, i: usize, j: usize) -> f64 {
        self.a.glyphs[i].bbox.center().distance(self.b.glyphs[j].bbox.center() + self.shift)
    }

    /// May `a`'s glyph `i` become `b`'s glyph `j` (the same symbol)?
    fn related(&self, m: &M, i: usize, j: usize) -> bool {
        let class = m.ca[i];
        // as often in both: every one of them goes somewhere
        if self.count_a.get(&class) == self.count_b.get(&class) {
            return true;
        }
        if self.distance(i, j) < NEAR * EM {
            return true;
        }
        let (Some(x), Some(y)) = (self.a.atom(i), self.b.atom(j)) else { return false };
        // some glyph of `a` that `fa` picks already became one of `b` that `fb` picks
        let linked = |fa: &dyn Fn(u32) -> bool, fb: &dyn Fn(u32) -> bool| m.pairs.iter().any(|p| p.a.zip(p.b).is_some_and(|(g, h)| fa(g) && fb(h)));
        let atom = |s: &'a Spanned, g: u32| s.atom_of.get(g as usize).copied().flatten();
        // a script or part of a structure whose base or structure became the other's
        if let (Some(pa), Some(pb)) = (x.parent, y.parent)
            && linked(&|g| atom(self.a, g) == Some(pa), &|h| atom(self.b, h) == Some(pb))
        {
            return true;
        }
        // the same role and place in two terms that became each other
        let term = |s: &'a Spanned, g: u32| s.atom(g as usize).and_then(|at| at.term);
        match (x.term, y.term) {
            (Some(ta), Some(tb)) if x.role == y.role && x.place == y.place => {
                linked(&|g| term(self.a, g) == Some(ta), &|h| term(self.b, h) == Some(tb))
            }
            _ => false,
        }
    }
}

/// Where `needle` first occurs in `hay`, as a byte range.
fn find(hay: &str, needle: &str) -> Option<std::ops::Range<u32>> {
    find_nth(hay, needle, 1)
}

/// Where the `n`th occurrence (from 1) of `needle` is in `hay`, as a byte range.
fn find_nth(hay: &str, needle: &str, n: u32) -> Option<std::ops::Range<u32>> {
    if needle.is_empty() {
        return None;
    }
    let (i, _) = hay.match_indices(needle).nth(n.max(1) as usize - 1)?;
    Some(i as u32..(i + needle.len()) as u32)
}

/// Put two typeset equations in correspondence (see the module docs).
pub fn correspond(a: &Spanned, b: &Spanned, o: &MatchOptions) -> Correspondence {
    let (na, nb) = (a.glyphs.len().min(MAX_GLYPHS), b.glyphs.len().min(MAX_GLYPHS));
    let sigs: Vec<Signature> = a
        .glyphs
        .iter()
        .map(|g| Signature::of(g.outline(&a.path).elements(), g.bbox))
        .chain(b.glyphs.iter().map(|g| Signature::of(g.outline(&b.path).elements(), g.bbox)))
        .collect();
    let cls = classes(a, b, &sigs);
    let (ca, cb) = cls.split_at(a.glyphs.len());
    let mut m = M { a, b, ca: ca.to_vec(), cb: cb.to_vec(), used_a: vec![false; a.glyphs.len()], used_b: vec![false; b.glyphs.len()], pairs: vec![] };
    // glyphs beyond the cap only fade
    for i in na..a.glyphs.len() {
        m.used_a[i] = true;
    }
    for j in nb..b.glyphs.len() {
        m.used_b[j] = true;
    }
    let marked = !o.hints.is_empty() || !a.parsed.tags.is_empty() || !o.cancel.is_empty() || a.parsed.atoms.iter().any(|at| at.cancel.is_some());

    // 1. cancels: struck out, never paired
    let mut cancels: Vec<(usize, u16)> = (0..na).filter_map(|g| a.atom(g).and_then(|at| at.cancel).map(|c| (g, c))).collect();
    let mut next_group = a.parsed.atoms.iter().filter_map(|at| at.cancel).max().map_or(0, |c| c + 1);
    for text in o.cancel {
        if let Some(r) = find(&a.latex, text) {
            for g in M::glyphs_in(a, r) {
                if !cancels.iter().any(|(x, _)| *x == g) {
                    cancels.push((g, next_group));
                }
            }
            next_group = next_group.saturating_add(1);
        }
    }
    for &(g, _) in &cancels {
        m.used_a[g] = true;
    }

    // 2. hints (pairs, and fades: a hint with one side only) and tags
    let (mut fade_a, mut fade_b) = (vec![], vec![]);
    for h in o.hints {
        let ra = find_nth(&a.latex, &h.a, h.na.unwrap_or(1));
        let rb = find_nth(&b.latex, &h.b, h.nb.unwrap_or(1));
        match (ra, rb) {
            (Some(ra), Some(rb)) => {
                let (ga, gb) = (M::glyphs_in(a, ra), M::glyphs_in(b, rb));
                split_merge(&mut m, &ga, &gb, Reason::Hint);
            }
            (Some(ra), None) if h.b.is_empty() => {
                for g in M::glyphs_in(a, ra) {
                    if g < na && !m.used_a[g] {
                        m.used_a[g] = true;
                        fade_a.push(g);
                    }
                }
            }
            (None, Some(rb)) if h.a.is_empty() => {
                for g in M::glyphs_in(b, rb) {
                    if g < nb && !m.used_b[g] {
                        m.used_b[g] = true;
                        fade_b.push(g);
                    }
                }
            }
            _ => {}
        }
    }
    for (ti, name) in a.parsed.tags.iter().enumerate() {
        let Some(tj) = b.parsed.tags.iter().position(|t| t == name) else { continue };
        let ga: Vec<usize> = (0..na).filter(|g| a.atom(*g).is_some_and(|at| at.tag == Some(ti as u16))).collect();
        let gb: Vec<usize> = (0..nb).filter(|g| b.atom(*g).is_some_and(|at| at.tag == Some(tj as u16))).collect();
        split_merge(&mut m, &ga, &gb, Reason::Tag);
    }

    // 3. terms: the same side in order, then across sides (transposed)
    if a.coded && b.coded {
        let ta = &a.parsed.terms;
        let tb = &b.parsed.terms;
        let mut done_a = vec![false; ta.len()];
        let mut done_b = vec![false; tb.len()];
        let mut term_pairs: Vec<(usize, usize, bool)> = vec![];
        let mut sides: Vec<(u16, u16)> = ta.iter().map(|t| (t.row, t.side)).chain(tb.iter().map(|t| (t.row, t.side))).collect();
        sides.sort_unstable();
        sides.dedup();
        for (row, side) in sides {
            let ia: Vec<usize> = (0..ta.len()).filter(|i| ta[*i].row == row && ta[*i].side == side).collect();
            let ib: Vec<usize> = (0..tb.len()).filter(|j| tb[*j].row == row && tb[*j].side == side).collect();
            let xa: Vec<&str> = ia.iter().map(|i| ta[*i].norm.as_str()).collect();
            let xb: Vec<&str> = ib.iter().map(|j| tb[*j].norm.as_str()).collect();
            for (p, q) in lcs(&xa, &xb) {
                done_a[ia[p]] = true;
                done_b[ib[q]] = true;
                term_pairs.push((ia[p], ib[q], false));
            }
        }
        for i in 0..ta.len() {
            if done_a[i] {
                continue;
            }
            // the same term elsewhere: same row first
            let cand = (0..tb.len())
                .filter(|j| !done_b[*j] && tb[*j].norm == ta[i].norm)
                .min_by_key(|j| (tb[*j].row != ta[i].row, tb[*j].row.abs_diff(ta[i].row)));
            if let Some(j) = cand {
                done_a[i] = true;
                done_b[j] = true;
                let transposed = ta[i].row == tb[j].row && ta[i].side != tb[j].side;
                term_pairs.push((i, j, transposed));
            }
        }
        for (i, j, transposed) in term_pairs {
            let (x, y) = (&ta[i], &tb[j]);
            // the sign travels with its term: + into − when it changes side
            if let (Some(sa), Some(sb)) = (x.sign_atom, y.sign_atom) {
                let (ga, gb) = (M::glyphs_of_atoms(a, sa..sa + 1), M::glyphs_of_atoms(b, sb..sb + 1));
                if let (Some(&g), Some(&h)) = (ga.first(), gb.first()) {
                    m.pair(g, h, Reason::Sign, transposed);
                }
            }
            let (ga, gb) = (M::glyphs_of_atoms(a, x.atoms.clone()), M::glyphs_of_atoms(b, y.atoms.clone()));
            m.pair_lists(&ga, &gb, Reason::Term, transposed);
        }
    }

    // 4. glyphs: in order, then the same symbol anywhere. A number worked out (20 − 5 into 15) is new: its digits
    // don't come from the digits of the sum, which fades out as the result fades in.
    // (the numbers it shows: not the digits of a colour it gives)
    let shown_a = super::parse::strip_colours(&a.parsed.display);
    let numbers_a: Vec<&str> = shown_a.split(|c: char| !(c.is_ascii_digit() || c == '.')).filter(|n| !n.is_empty()).collect();
    let worked_out = |j: usize| {
        b.atom(j)
            .and_then(|at| at.term)
            .and_then(|t| b.parsed.terms.get(t as usize))
            .is_some_and(|t| t.norm.bytes().all(|c| c.is_ascii_digit() || c == b'.') && !numbers_a.contains(&t.norm.as_str()))
    };
    let ga: Vec<usize> = (0..na).collect();
    let gb: Vec<usize> = (0..nb).filter(|j| !(a.coded && b.coded && worked_out(*j))).collect();
    if a.coded && b.coded {
        let left = Leftovers::new(a, b, &m.ca, &m.cb);
        m.pair_related(&ga, &gb, &left);
    } else {
        // untraced: shapes are all there is
        m.pair_lists(&ga, &gb, Reason::Order, false);
    }
    // a relation that changes (an inequality turning round, = into ≤) stays a relation
    let rel = |s: &Spanned, g: usize| s.atom(g).is_some_and(|at| at.role == Role::Rel && at.depth == 0);
    let ra: Vec<usize> = (0..na).filter(|i| !m.used_a[*i] && rel(a, *i)).collect();
    let rb: Vec<usize> = (0..nb).filter(|j| !m.used_b[*j] && rel(b, *j)).collect();
    if ra.len() == rb.len() {
        for (&i, &j) in ra.iter().zip(&rb) {
            m.pair(i, j, Reason::Symbol, false);
        }
    }
    // a slash becomes a fraction bar and back
    let slash = |s: &Spanned, g: usize| s.atom(g).is_some_and(|at| s.text(at) == "/");
    let rule = |s: &Spanned, g: usize| s.glyphs[g].kind == GlyphKind::Rule;
    for i in 0..na {
        if m.used_a[i] || !(slash(a, i) || rule(a, i)) {
            continue;
        }
        let want_rule = slash(a, i);
        let ci = a.glyphs[i].bbox.center();
        let j = (0..nb)
            .filter(|j| !m.used_b[*j] && if want_rule { rule(b, *j) } else { slash(b, *j) })
            .min_by(|x, y| b.glyphs[*x].bbox.center().distance(ci).total_cmp(&b.glyphs[*y].bbox.center().distance(ci)));
        if let Some(j) = j {
            m.pair(i, j, Reason::Fold, false);
            if let Some(p) = m.pairs.last_mut() {
                p.motion = Motion::Morph;
            }
        }
    }
    // copies: a leftover glyph splits from (merges into) the nearest glyph of the same symbol
    if o.copies {
        for j in 0..nb {
            // copies are of symbols (a coefficient multiplied out), not of operators: a new + or = fades in
            if m.used_b[j] || b.atom(j).is_some_and(|at| operator(at.role)) || (a.coded && b.coded && worked_out(j)) {
                continue;
            }
            let cj = b.glyphs[j].bbox.center();
            let src = (0..na)
                .filter(|i| m.ca[*i] == m.cb[j] && !cancels.iter().any(|(g, _)| g == i))
                .min_by(|x, y| a.glyphs[*x].bbox.center().distance(cj).total_cmp(&a.glyphs[*y].bbox.center().distance(cj)));
            if let Some(i) = src {
                m.used_b[j] = true;
                m.pairs.push(Pair {
                    a: Some(i as u32),
                    b: Some(j as u32),
                    motion: Motion::Split,
                    reason: Reason::Copy,
                    arc: 0.0,
                    transposed: false,
                    travel: false,
                    lift: 1.0,
                    order: 0.0,
                    group: None,
                });
            }
        }
        for i in 0..na {
            if m.used_a[i] || a.atom(i).is_some_and(|at| operator(at.role)) {
                continue;
            }
            let ci = a.glyphs[i].bbox.center();
            let dst = (0..nb)
                .filter(|j| m.cb[*j] == m.ca[i] && !(a.coded && b.coded && worked_out(*j)))
                .min_by(|x, y| b.glyphs[*x].bbox.center().distance(ci).total_cmp(&b.glyphs[*y].bbox.center().distance(ci)));
            // a glyph far from its kind fades where it is rather than fly across to merge, unless terms of one side
            // are being collected (it stays on its side of the relation)
            let side = |s: &Spanned, g: usize| s.atom(g).and_then(|at| at.term).and_then(|t| s.parsed.terms.get(t as usize)).map(|t| (t.row, t.side));
            let collected = |j: usize| a.coded && b.coded && side(a, i).is_some() && side(a, i) == side(b, j);
            if let Some(j) = dst.filter(|j| b.glyphs[*j].bbox.center().distance(ci) < TRAVEL * EM || collected(*j)) {
                m.used_a[i] = true;
                m.pairs.push(Pair {
                    a: Some(i as u32),
                    b: Some(j as u32),
                    motion: Motion::Merge,
                    reason: Reason::Copy,
                    arc: 0.0,
                    transposed: false,
                    travel: false,
                    lift: 1.0,
                    order: 0.0,
                    group: None,
                });
            }
        }
    }

    // 5. the rest fades; cancels
    let mut pairs = m.pairs;
    let (used_a, used_b) = (m.used_a, m.used_b);
    for (g, c) in &cancels {
        pairs.push(Pair {
            a: Some(*g as u32),
            b: None,
            motion: Motion::Cancel,
            reason: Reason::None,
            arc: 0.0,
            transposed: false,
            travel: false,
            lift: 1.0,
            order: 0.0,
            group: Some(*c),
        });
    }
    for (i, used) in used_a.iter().enumerate() {
        if !used || i >= na || fade_a.contains(&i) {
            pairs.push(Pair {
                a: Some(i as u32),
                b: None,
                motion: Motion::FadeOut,
                reason: Reason::None,
                arc: 0.0,
                transposed: false,
                travel: false,
                lift: 1.0,
                order: 0.0,
                group: None,
            });
        }
    }
    for (j, used) in used_b.iter().enumerate() {
        if !used || j >= nb || fade_b.contains(&j) {
            pairs.push(Pair {
                a: None,
                b: Some(j as u32),
                motion: Motion::FadeIn,
                reason: Reason::None,
                arc: 0.0,
                transposed: false,
                travel: false,
                lift: 1.0,
                order: 0.0,
                group: None,
            });
        }
    }

    // arcs and order, with b where a step puts it (its first relation where a's is): glyphs that travel far (and
    // terms that change side) arc clear of the line, the rest arc a little more the farther they go
    let shift = splinx_geom::Vec2::new(rel_shift(a, b), 0.0);
    let at_b = |j: u32| b.glyphs[j as usize].bbox.center() + shift;
    let dist = |p: &Pair| p.a.zip(p.b).map(|(i, j)| a.glyphs[i as usize].bbox.center().distance(at_b(j)));
    // the relations on b's line (where a step puts them): a glyph that passes one travels over (or under) it
    let rels: Vec<f64> = (0..nb).filter(|g| b.atom(*g).is_some_and(|at| at.role == Role::Rel && at.depth == 0)).map(|g| at_b(g as u32).x).collect();
    for p in &mut pairs {
        let crosses = p.a.zip(p.b).is_some_and(|(i, j)| {
            let (x0, x1) = (a.glyphs[i as usize].bbox.center().x, at_b(j).x);
            let (lo, hi) = (x0.min(x1), x0.max(x1));
            rels.iter().any(|r| *r > lo + 0.2 * EM && *r < hi - 0.2 * EM)
        });
        p.travel = p.transposed || crosses || dist(p).is_some_and(|d| d > TRAVEL * EM);
    }
    // two glyphs that change places on the line (one going left past one going right): one of them travels. The
    // one going left does, unless every glyph it changes places with moves more than twice as far: then those travel
    // over it and it slides. (The minus of `s - 1` becoming the leading minus of `-(1 - s)` hops one place left
    // while the `s` crosses the whole group: the `s` passes over, the minus doesn't loop high over a short hop.)
    let span = |p: &Pair| p.a.zip(p.b).map(|(i, j)| (a.glyphs[i as usize].bbox.center().x, at_b(j).x));
    let mut swaps: Vec<usize> = vec![];
    for i in 0..pairs.len() {
        let Some((x0, x1)) = span(&pairs[i]).filter(|(x0, x1)| x1 < &(x0 - 0.3 * EM)) else { continue };
        if pairs[i].travel {
            continue;
        }
        let crossing: Vec<(usize, f64)> = pairs
            .iter()
            .enumerate()
            .filter(|(k, q)| *k != i && !matches!(q.motion, Motion::FadeIn | Motion::FadeOut))
            .filter_map(|(k, q)| span(q).filter(|(y0, y1)| *y1 > y0 + 0.3 * EM && *y0 < x0 && *y1 > x1).map(|(y0, y1)| (k, y1 - y0)))
            .collect();
        if crossing.is_empty() {
            continue;
        }
        if crossing.iter().all(|(_, d)| *d > 2.0 * (x0 - x1)) {
            swaps.extend(crossing.iter().map(|(k, _)| *k));
        } else {
            swaps.push(i);
        }
    }
    for i in swaps {
        pairs[i].travel = true;
    }
    let dir = |p: &Pair| p.a.zip(p.b).map(|(i, j)| at_b(j).x >= a.glyphs[i as usize].bbox.center().x);
    let both_ways = pairs.iter().filter(|p| p.travel).filter_map(dir).collect::<std::collections::BTreeSet<bool>>().len() == 2;
    let bw = b.bx.width.max(1e-6);
    let aw = a.bx.width.max(1e-6);
    for p in &mut pairs {
        let (pa, pb) = (p.a.map(|i| a.glyphs[i as usize].bbox.center()), p.b.map(at_b));
        if let (Some(pa), Some(pb)) = (pa, pb) {
            let d = pa.distance(pb);
            // a fraction's denominator travels under the line, its numerator over it
            let place = |s: &Spanned, g: Option<u32>| g.and_then(|g| s.atom(g as usize)).map(|at| at.place);
            use super::parse::Place;
            let below = matches!(place(a, p.a), Some(Place::Den)) || matches!(place(b, p.b), Some(Place::Den));
            let above = matches!(place(a, p.a), Some(Place::Num)) || matches!(place(b, p.b), Some(Place::Num));
            let rightward = pb.x >= pa.x;
            // a positive arc passes over going right and under going left
            let over = |deg: f64| if rightward { deg } else { -deg };
            p.arc = if p.travel {
                // the apex CLEAR em off the line, whatever the distance
                let deg = (4.0 * (2.0 * CLEAR * EM / d.max(1e-6)).atan()).to_degrees().min(TRANSPOSE_ARC);
                if below && !above {
                    -over(deg)
                } else if both_ways && !rightward {
                    // glyphs crossing both ways: the ones going left pass under
                    deg
                } else {
                    over(deg)
                }
            } else {
                let deg = AUTO_ARC * (d / (AUTO_REACH * EM)).min(1.0);
                if below && !above {
                    -over(deg)
                } else if above && !below {
                    over(deg)
                } else {
                    deg
                }
            };
        }
        // what travels lifts off first; the rest follows left to right
        p.order = match (pa, pb) {
            _ if p.travel => 0.0,
            (_, Some(pb)) => ((pb.x - shift.x) / bw).clamp(0.0, 1.0),
            (Some(pa), None) => (pa.x / aw).clamp(0.0, 1.0),
            _ => 0.0,
        };
    }
    pairs.sort_by_key(|p| (p.b.is_none(), p.b, p.a));

    // carry: glyphs that keep their order, over the longer equation; or the variables both share, whichever is more
    // (a rewrite of a short equation keeps its variables even when few glyphs stay in order)
    let carry = (na >= 3 && nb >= 3).then(|| {
        let order = lcs(&ca[..na], &cb[..nb]).len() as f64 / na.max(nb) as f64;
        let (va, vb) = (variables(a), variables(b));
        let union = va.union(&vb).count();
        let shared = if union == 0 { 0.0 } else { va.intersection(&vb).count() as f64 / union as f64 };
        order.max(shared)
    });
    let replace = o.replace || (!marked && !o.force && carry.is_some_and(|c| c < CARRY_MIN));
    let advice = (replace && !o.replace).then(|| {
        format!(
            "only {} % of the glyphs carry over: shown as one statement replacing the other. If it rewrites the first, pair the parts that become each other (hints, or \\morphid in both sources); force: true morphs anyway",
            (100.0 * carry.unwrap_or(0.0)).round()
        )
    });
    let mut c = Correspondence { pairs, carry, replace, advice };
    if !c.replace {
        settle(a, b, &mut c);
    }
    c
}

/// Turn travelling glyphs to the other side of the line where that makes fewer glyphs run into each other on the way
/// ([`super::pose::collisions`], 12 in-betweens): two travellers crossing, or one passing through what moves on the
/// line. Greedy, one traveller at a time, at most twice over.
fn settle(a: &Spanned, b: &Spanned, c: &mut Correspondence) {
    let travellers: Vec<usize> = c.pairs.iter().enumerate().filter(|(_, p)| p.travel && p.arc.abs() > 1e-9).map(|(i, _)| i).collect();
    if travellers.is_empty() || travellers.len() > 24 {
        return;
    }
    let (xa, xb) = super::pose::aligned(a, b);
    let o = super::pose::PoseOptions::default();
    let count = |c: &Correspondence| super::pose::collisions(a, b, c, xa, xb, &o, 12).len();
    let mut best = count(c);
    for _ in 0..2 {
        if best == 0 {
            return;
        }
        for &i in &travellers {
            c.pairs[i].arc = -c.pairs[i].arc;
            let n = count(c);
            if n < best {
                best = n;
            } else {
                c.pairs[i].arc = -c.pairs[i].arc;
            }
        }
    }
    // two travellers on one side of the line: one passes farther out
    for &i in &travellers {
        if best == 0 {
            return;
        }
        c.pairs[i].lift = 2.0;
        let n = count(c);
        if n < best {
            best = n;
        } else {
            c.pairs[i].lift = 1.0;
        }
    }
}

/// How far a step moves `b` sideways so its first relation (on the line) is where `a`'s is; 0 when either has none.
pub fn rel_shift(a: &Spanned, b: &Spanned) -> f64 {
    let rel = |s: &Spanned| {
        (0..s.glyphs.len()).find(|g| s.atom(*g).is_some_and(|at| at.role == Role::Rel && at.depth == 0)).map(|g| s.glyphs[g].bbox.center().x)
    };
    match (rel(a), rel(b)) {
        (Some(x0), Some(x1)) => x0 - x1,
        _ => 0.0,
    }
}

/// Operators, relations, punctuation and brackets: never copied or merged.
fn operator(r: Role) -> bool {
    matches!(r, Role::Bin | Role::Rel | Role::Punct | Role::Open | Role::Close)
}

/// The variables of an equation: the texts of its ordinary letters and symbol commands (`x`, `\\theta`, `\\pi`).
fn variables(s: &Spanned) -> std::collections::BTreeSet<&str> {
    s.parsed
        .atoms
        .iter()
        .filter(|at| at.role == Role::Ord)
        .map(|at| s.text(at))
        .filter(|t| {
            matches!(t.as_bytes(), [c] if c.is_ascii_alphabetic())
                || (t.starts_with('\\') && t.len() > 2 && t[1..].bytes().all(|c| c.is_ascii_alphabetic()))
        })
        .collect()
}

/// Pair two marked parts: in order by class, the rest in order; extra glyphs split from (merge into) the nearest.
fn split_merge(m: &mut M, ga: &[usize], gb: &[usize], reason: Reason) {
    m.pair_lists(ga, gb, reason, false);
    let ra: Vec<usize> = ga.iter().copied().filter(|i| !m.used_a[*i]).collect();
    let rb: Vec<usize> = gb.iter().copied().filter(|j| !m.used_b[*j]).collect();
    for (&i, &j) in ra.iter().zip(&rb) {
        m.pair(i, j, reason, false);
    }
    let (a, b) = (m.a, m.b);
    for &i in ra.iter().skip(rb.len()) {
        let ci = a.glyphs[i].bbox.center();
        if let Some(&j) =
            gb.iter().min_by(|x, y| (b.glyphs[**x].bbox.center().x - ci.x).abs().total_cmp(&(b.glyphs[**y].bbox.center().x - ci.x).abs()))
        {
            m.used_a[i] = true;
            m.pairs.push(Pair {
                a: Some(i as u32),
                b: Some(j as u32),
                motion: Motion::Merge,
                reason,
                arc: 0.0,
                transposed: false,
                travel: false,
                lift: 1.0,
                order: 0.0,
                group: None,
            });
        }
    }
    for &j in rb.iter().skip(ra.len()) {
        let cj = b.glyphs[j].bbox.center();
        if let Some(&i) =
            ga.iter().min_by(|x, y| (a.glyphs[**x].bbox.center().x - cj.x).abs().total_cmp(&(a.glyphs[**y].bbox.center().x - cj.x).abs()))
        {
            m.used_b[j] = true;
            m.pairs.push(Pair {
                a: Some(i as u32),
                b: Some(j as u32),
                motion: Motion::Split,
                reason,
                arc: 0.0,
                transposed: false,
                travel: false,
                lift: 1.0,
                order: 0.0,
                group: None,
            });
        }
    }
}

/// The bounding box of glyphs `gs` of `s`.
pub fn bounds(s: &Spanned, gs: impl IntoIterator<Item = usize>) -> Option<Rect> {
    gs.into_iter().filter_map(|g| s.glyphs.get(g)).map(|g| g.bbox).reduce(|x, y| x.union(y))
}

/// An outline of `s`'s glyph `g`.
pub fn outline(s: &Spanned, g: usize) -> BezPath {
    s.glyphs.get(g).map(|x| x.outline(&s.path)).unwrap_or_default()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::super::parse::{Role, parse};
    use super::super::{Glyph, GlyphKind, Spanned};
    use super::*;
    use crate::equation::EqBox;

    /// A source "typeset" without TeX: one glyph per atom, 5 pt apart on one line (numerators up, denominators down,
    /// a fraction a rule), each atom's glyph a box whose shape depends on its text, traced to its atom.
    pub(crate) fn fake(latex: &str) -> Spanned {
        let parsed = parse(latex, true);
        let mut path = BezPath::new();
        let mut glyphs = vec![];
        let mut atom_of = vec![];
        let mut x = 0.0;
        for (i, at) in parsed.atoms.iter().enumerate() {
            let text = &latex[at.src.start as usize..at.src.end as usize];
            let y = match at.place {
                super::super::parse::Place::Num => -6.0,
                super::super::parse::Place::Den => 6.0,
                super::super::parse::Place::Sup => -4.0,
                _ => 0.0,
            };
            // a shape per text: its aspect and its number of separate pieces depend on the text
            let hash = text.bytes().fold(7u32, |h, c| h.wrapping_mul(31).wrapping_add(u32::from(c)));
            let (w, h, kind) =
                if at.role == Role::Frac { (8.0, 0.4, GlyphKind::Rule) } else { (3.0, 3.0 + f64::from(hash % 4) * 1.5, GlyphKind::Glyph) };
            let start = path.elements().len() as u32;
            let pieces = if kind == GlyphKind::Rule { 1 } else { 1 + (hash / 4) % 3 };
            for k in 0..pieces {
                let x0 = x + w * f64::from(k) / f64::from(pieces);
                let x1 = x + w * f64::from(k + 1) / f64::from(pieces) - if pieces > 1 { 0.2 } else { 0.0 };
                path.move_to((x0, y));
                path.line_to((x1, y));
                path.line_to((x1, y - h));
                path.line_to((x0, y - h));
                path.close_path();
            }
            let end = path.elements().len() as u32;
            let bbox = Rect::new(x, y - h, x + w, y);
            glyphs.push(Glyph { kind, elems: start..end, id: 0, fill: 0, bbox });
            atom_of.push(Some(i as u32));
            if at.role != Role::Frac && at.place != super::super::parse::Place::Num {
                x += 5.0;
            }
        }
        Spanned { latex: latex.into(), path, bx: EqBox { width: x, height: 20.0, baseline: 10.0 }, glyphs, parsed, atom_of, coded: true, note: None }
    }

    /// (text in a, text in b, motion) of every pair, by atom text.
    pub(crate) fn described(a: &Spanned, b: &Spanned, c: &Correspondence) -> Vec<(String, String, Motion)> {
        let t = |s: &Spanned, g: Option<u32>| g.and_then(|g| s.atom(g as usize)).map_or(String::from("·"), |at| s.text(at).to_string());
        c.pairs.iter().map(|p| (t(a, p.a), t(b, p.b), p.motion)).collect()
    }

    fn has(d: &[(String, String, Motion)], a: &str, b: &str, m: Motion) -> bool {
        d.iter().any(|(x, y, z)| x == a && y == b && *z == m)
    }

    #[test]
    fn a_term_crossing_the_equals_sign_flips_its_sign() {
        let (a, b) = (fake("2x + 3 = 7"), fake("2x = 7 - 3"));
        let c = correspond(&a, &b, &MatchOptions::default());
        let d = described(&a, &b, &c);
        assert!(has(&d, "+", "-", Motion::Morph), "{d:?}");
        assert!(has(&d, "3", "3", Motion::Move));
        assert!(has(&d, "7", "7", Motion::Move));
        assert!(has(&d, "=", "=", Motion::Move));
        let three = c.pairs.iter().find(|p| p.reason == Reason::Term && a.text(a.atom(p.a.unwrap() as usize).unwrap()) == "3").unwrap();
        assert!(three.transposed && three.arc > 0.0, "{three:?}");
        assert!(!c.replace && c.carry.unwrap() > 0.5);
        assert!(c.pairs.iter().all(|p| p.motion != Motion::FadeIn && p.motion != Motion::FadeOut), "{d:?}");
    }

    #[test]
    fn cancelled_parts_are_struck_and_the_rest_closes_up() {
        let (a, b) = (fake("\\frac{\\cancel{3}x}{\\cancel{3}} = 5"), fake("x = 5"));
        let c = correspond(&a, &b, &MatchOptions::default());
        let groups: Vec<u16> = c.pairs.iter().filter(|p| p.motion == Motion::Cancel).filter_map(|p| p.group).collect();
        assert_eq!(groups.len(), 2);
        assert_ne!(groups[0], groups[1], "each \\cancel struck as one");
        let d = described(&a, &b, &c);
        assert!(has(&d, "x", "x", Motion::Move) && has(&d, "5", "5", Motion::Move), "{d:?}");
        assert!(has(&d, "\\frac", "·", Motion::FadeOut), "the bar goes: {d:?}");
        assert!(!c.replace, "marks never replace");
        // the same by name instead of by \cancel
        let (a2, b2) = (fake("\\frac{3x}{3} = 5"), fake("x = 5"));
        let c2 = correspond(&a2, &b2, &MatchOptions { cancel: &["3x}{3".into()], ..Default::default() });
        assert_eq!(c2.pairs.iter().filter(|p| p.motion == Motion::Cancel).count(), 3);
    }

    #[test]
    fn different_statements_replace_each_other() {
        let (a, b) = (fake("a + b = c"), fake("p q r s t"));
        let c = correspond(&a, &b, &MatchOptions::default());
        assert!(c.replace && c.carry.unwrap() < CARRY_MIN && c.advice.is_some());
        assert!(!correspond(&a, &b, &MatchOptions { force: true, ..Default::default() }).replace);
    }

    #[test]
    fn hints_and_tags_pair_what_they_name() {
        let (a, b) = (fake("p + q"), fake("u + v"));
        let hints = [Hint { a: "p".into(), b: "v".into(), ..Default::default() }, Hint { a: "q".into(), b: "u".into(), ..Default::default() }];
        let c = correspond(&a, &b, &MatchOptions { hints: &hints, ..Default::default() });
        let d = described(&a, &b, &c);
        assert!(has(&d, "p", "v", Motion::Morph) && has(&d, "q", "u", Motion::Morph), "{d:?}");
        let (a, b) = (fake("\\morphid{s}{p} + q"), fake("\\morphid{s}{w} + q"));
        let d = described(&a, &b, &correspond(&a, &b, &MatchOptions::default()));
        assert!(has(&d, "p", "w", Motion::Morph), "{d:?}");
    }

    /// The Pairs… editor's hints: which occurrence of a text is meant, and one side empty for a fade.
    #[test]
    fn hints_name_an_occurrence_and_one_sided_hints_fade() {
        let (a, b) = (fake("x + x = y"), fake("y = x + x"));
        let h = |a: &str, b: &str, na: Option<u32>, nb: Option<u32>| Hint { a: a.into(), b: b.into(), na, nb };
        // the second x of a becomes the first x of b
        let hints = [h("x", "x", Some(2), Some(1))];
        let c = correspond(&a, &b, &MatchOptions { hints: &hints, ..Default::default() });
        let xs = |s: &Spanned| (0..s.glyphs.len() as u32).filter(|g| s.atom(*g as usize).is_some_and(|at| s.text(at) == "x")).collect::<Vec<_>>();
        let (xa, xb) = (xs(&a), xs(&b));
        let p = c.pairs.iter().find(|p| p.a == Some(xa[1])).unwrap();
        assert_eq!((p.b, p.reason), (Some(xb[0]), Reason::Hint), "{p:?}");
        // fades: the first x of a fades out, the y of b fades in; every glyph still takes part once
        let hints = [h("x", "", None, None), h("", "y", None, None)];
        let c = correspond(&a, &b, &MatchOptions { hints: &hints, ..Default::default() });
        let out = c.pairs.iter().find(|p| p.a == Some(xa[0])).unwrap();
        assert_eq!((out.b, out.motion), (None, Motion::FadeOut));
        let yb = (0..b.glyphs.len() as u32).find(|g| b.atom(*g as usize).is_some_and(|at| b.text(at) == "y")).unwrap();
        let inn = c.pairs.iter().find(|p| p.b == Some(yb)).unwrap();
        assert_eq!((inn.a, inn.motion), (None, Motion::FadeIn));
        for g in 0..a.glyphs.len() as u32 {
            assert_eq!(c.pairs.iter().filter(|p| p.a == Some(g)).count(), 1, "glyph {g} of a");
        }
        for g in 0..b.glyphs.len() as u32 {
            assert_eq!(c.pairs.iter().filter(|p| p.b == Some(g)).count(), 1, "glyph {g} of b");
        }
        // an occurrence that isn't there does nothing
        let hints = [h("x", "x", Some(9), None)];
        assert_eq!(correspond(&a, &b, &MatchOptions { hints: &hints, ..Default::default() }), correspond(&a, &b, &MatchOptions::default()));
    }

    #[test]
    fn expansions_copy_and_collections_merge() {
        let (a, b) = (fake("2(x + 3)"), fake("2x + 2 \\cdot 3"));
        let c = correspond(&a, &b, &MatchOptions { copies: true, ..Default::default() });
        let d = described(&a, &b, &c);
        assert!(has(&d, "2", "2", Motion::Split), "{d:?}");
        assert!(!correspond(&a, &b, &MatchOptions::default()).pairs.iter().any(|p| p.motion == Motion::Split), "copies are off by default");
        let (a, b) = (fake("x + x"), fake("2x"));
        let d = described(&a, &b, &correspond(&a, &b, &MatchOptions { copies: true, ..Default::default() }));
        assert!(has(&d, "x", "x", Motion::Merge), "{d:?}");
    }

    /// A leftover symbol pairs only where it is no guess: a 1 of one factor doesn't fly into an unrelated term.
    #[test]
    fn unrelated_leftovers_fade_rather_than_fly() {
        // the 1 of (x + 1) has no 1 to become: it goes; the 2 of (x + 2) is in a once and b twice, so it may only
        // become a 2 that is near it or belongs with it, not the exponent of x^2
        let (a, b) = (fake("(x + 1)(x + 2) = 0"), fake("x^2 + 3x + 2 = 0"));
        let c = correspond(&a, &b, &MatchOptions::default());
        let d = described(&a, &b, &c);
        let exponent = c
            .pairs
            .iter()
            .find(|p| p.b.and_then(|g| b.atom(g as usize)).is_some_and(|at| b.text(at) == "2" && at.place == super::super::parse::Place::Sup))
            .unwrap();
        assert_eq!(exponent.motion, Motion::FadeIn, "{d:?}");
        assert!(has(&d, "1", "·", Motion::FadeOut), "{d:?}");
        // a symbol as often in both still goes wherever it went
        let (a, b) = (fake("2x = 4"), fake("x = \\frac{4}{2}"));
        let d = described(&a, &b, &correspond(&a, &b, &MatchOptions::default()));
        assert!(has(&d, "2", "2", Motion::Move) && has(&d, "4", "4", Motion::Move), "{d:?}");
    }

    #[test]
    fn a_slash_folds_into_a_fraction_bar_and_the_denominator_goes_under() {
        let (a, b) = (fake("a / b"), fake("\\frac{a}{b}"));
        let c = correspond(&a, &b, &MatchOptions::default());
        let d = described(&a, &b, &c);
        assert!(has(&d, "/", "\\frac", Motion::Morph), "{d:?}");
        let den = c.pairs.iter().find(|p| p.b.and_then(|g| b.atom(g as usize)).is_some_and(|at| b.text(at) == "b")).unwrap();
        // b moves left (from after the slash to under the bar): a negative-going arc passes below
        let (pa, pb) = (a.glyphs[den.a.unwrap() as usize].bbox.center(), b.glyphs[den.b.unwrap() as usize].bbox.center());
        let mid = crate::eqmorph::pose::arc_point(pa, pb, 0.5, den.arc);
        assert!(den.arc.abs() > 1.0 && mid.y > (pa.y + pb.y) / 2.0 + 0.5, "bulging down: {den:?} {mid:?}");
        let num = c.pairs.iter().find(|p| p.b.and_then(|g| b.atom(g as usize)).is_some_and(|at| b.text(at) == "a")).unwrap();
        let (pa, pb) = (a.glyphs[num.a.unwrap() as usize].bbox.center(), b.glyphs[num.b.unwrap() as usize].bbox.center());
        let mid = crate::eqmorph::pose::arc_point(pa, pb, 0.5, num.arc);
        // a numerator moving sideways passes over
        assert!((pb.x - pa.x).abs() < 1.0 || mid.y < (pa.y + pb.y) / 2.0, "the numerator over: {num:?} {mid:?}");
    }

    #[test]
    fn longest_common_subsequence() {
        assert_eq!(lcs(&[1, 2, 3, 4], &[2, 4, 5]), [(1, 0), (3, 1)]);
        assert!(lcs::<u8>(&[], &[1]).is_empty());
    }

    /// `cargo test --release -p splinx-doc --lib bench_correspond -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn bench_correspond() {
        let (a, b) = (fake("x^2 + \\frac{b}{a}x + \\frac{c}{a} = 0"), fake("\\left(x + \\frac{b}{2a}\\right)^2 = \\frac{b^2 - 4ac}{4a^2}"));
        let n = 2000;
        let t0 = std::time::Instant::now();
        for _ in 0..n {
            std::hint::black_box(correspond(&a, &b, &MatchOptions::default()));
        }
        println!(
            "correspond: {:.1} us per pair of equations ({} + {} glyphs)",
            t0.elapsed().as_secs_f64() * 1e6 / n as f64,
            a.glyphs.len(),
            b.glyphs.len()
        );
    }
}
