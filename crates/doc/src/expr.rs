//! Property expressions: a small formula language that computes an animated property's value at each moment.
//!
//! An expression is maths on numbers, written the way Python writes it:
//!
//! ```text
//! value + 8 * sin(tau * t / 2)            # bob up and down every 2 s around the keyed value
//! wiggle(3, 5)                            # jitter by up to 5, about 3 times a second
//! u = linear(t, 1, 2, 0, 1)               # a local name: 0 at 1 s, 1 at 2 s
//! lerp(0, prop(12, "x"), ease(u, 0, 1, 0, 1))
//! ```
//!
//! - numbers, `+ - * / % **`, unary `-`, comparisons (`< <= > >= == !=`), `and`, `or`, `not` and
//!   `a if condition else b`; true is 1 and false is 0;
//! - names: `t` (or `time`, seconds), `value` (the property's value from its keys, or as drawn), `frame`, `fps`,
//!   `duration`, `pi`, `tau`, `e`, and local names given on earlier lines (`name = …`);
//! - several lines (or `;`) are allowed: every line but the last names a value, the last is the result;
//!   `#` starts a comment;
//! - functions: see [`FUNCTIONS`].
//!
//! Text is compiled once to a [`Program`]: a flat list of stack operations with constants folded and references to
//! other properties resolved to slots ([`Program::refs`]). References name a property by a literal object id and
//! property name, so every dependency is known before anything runs, and cycles are found when an expression is set
//! rather than while drawing. Evaluating allocates nothing but a small stack and never touches files, the clock or
//! the network: the value at a time is a pure function of the document and that time, the same on every thread and
//! platform. Random numbers and noise are hashes of their inputs and the property's seed.

use std::fmt;

/// The longest expression accepted, in bytes. Lexing, parsing and folding are linear in the length and nesting is
/// capped separately, so the limit only keeps a pasted runaway text from being stored; evaluation cost follows the
/// number of operations left after folding.
pub const MAX_SOURCE: usize = 65_536;
/// How deeply brackets and operators may nest.
const MAX_NESTING: usize = 64;
/// The most local names one expression may define.
const MAX_LOCALS: usize = 64;

/// What went wrong compiling an expression: a message and where (a byte offset into the text).
#[derive(Clone, Debug, PartialEq)]
pub struct ExprError {
    pub message: String,
    pub at: usize,
}

impl ExprError {
    pub(crate) fn new(message: impl Into<String>, at: usize) -> Self {
        Self { message: message.into(), at }
    }

    /// Line and column (both from 1) of the error in `src`.
    pub fn line_col(&self, src: &str) -> (usize, usize) {
        let mut at = self.at.min(src.len());
        while !src.is_char_boundary(at) {
            at -= 1;
        }
        let before = &src[..at];
        let line = before.matches('\n').count() + 1;
        let col = before.rsplit('\n').next().map_or(0, |l| l.chars().count()) + 1;
        (line, col)
    }

    /// The message with its line and column.
    pub fn describe(&self, src: &str) -> String {
        let (l, c) = self.line_col(src);
        format!("line {l}, column {c}: {}", self.message)
    }
}

impl fmt::Display for ExprError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

/// A property an expression reads: an object (none: the expression's own object) and a property name.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Ref {
    pub node: Option<u64>,
    pub prop: String,
}

/// How `loop` repeats a property's keys after its last key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoopMode {
    /// From the first key again.
    Cycle,
    /// Back and forth.
    PingPong,
    /// From the first key again, each repeat shifted by the change over one pass (a staircase).
    Offset,
    /// On at the rate it had at the last key.
    Continue,
}

impl LoopMode {
    fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "cycle" => Self::Cycle,
            "pingpong" => Self::PingPong,
            "offset" => Self::Offset,
            "continue" => Self::Continue,
            _ => return None,
        })
    }
}

/// The functions an expression can call: name, the fewest and the most arguments, and what it does.
pub const FUNCTIONS: &[(&str, usize, usize, &str)] = &[
    ("sin", 1, 1, "sine of an angle in radians"),
    ("cos", 1, 1, "cosine of an angle in radians"),
    ("tan", 1, 1, "tangent of an angle in radians"),
    ("asin", 1, 1, "inverse sine, radians"),
    ("acos", 1, 1, "inverse cosine, radians"),
    ("atan", 1, 1, "inverse tangent, radians"),
    ("atan2", 2, 2, "atan2(y, x): the angle of the point (x, y), radians"),
    ("sqrt", 1, 1, "square root"),
    ("abs", 1, 1, "absolute value"),
    ("sign", 1, 1, "-1, 0 or 1"),
    ("floor", 1, 1, "round down"),
    ("ceil", 1, 1, "round up"),
    ("round", 1, 1, "round to the nearest whole number"),
    ("exp", 1, 1, "e to the power x"),
    ("ln", 1, 1, "natural logarithm"),
    ("log", 1, 2, "log(x): base 10; log(x, b): base b"),
    ("pow", 2, 2, "pow(x, y): x to the power y"),
    ("hypot", 2, 2, "hypot(x, y): the length of (x, y)"),
    ("min", 1, 8, "the smallest argument"),
    ("max", 1, 8, "the largest argument"),
    ("clamp", 3, 3, "clamp(x, lo, hi)"),
    ("radians", 1, 1, "degrees to radians"),
    ("degrees", 1, 1, "radians to degrees"),
    ("lerp", 3, 3, "lerp(a, b, f): a to b a share f of the way"),
    ("step", 2, 2, "step(edge, x): 0 below the edge, 1 from it"),
    ("smoothstep", 3, 3, "smoothstep(a, b, x): 0 at a to 1 at b, eased at both ends"),
    ("linear", 3, 5, "linear(x, x0, x1, y0, y1): x0..x1 mapped to y0..y1, held outside; linear(x, y0, y1): x in 0..1"),
    ("ease", 3, 5, "like linear, eased at both ends"),
    ("easeIn", 3, 5, "like linear, eased at the start"),
    ("easeOut", 3, 5, "like linear, eased at the end"),
    ("easeBack", 3, 5, "like linear, past the end and back (the Back ease)"),
    ("easeElastic", 3, 5, "like linear, swinging round the end (the Elastic ease)"),
    ("easeBounce", 3, 5, "like linear, bouncing on the end (the Bounce ease)"),
    ("easeExpoIn", 3, 5, "like linear, exponential: slow, then fast at the end (the expoIn ease)"),
    ("easeExpoOut", 3, 5, "like linear, exponential: fast at the start, then slow (the expoOut ease)"),
    ("easeExpo", 3, 5, "like linear, exponential at both ends (the expo ease)"),
    ("easeSpring", 3, 5, "like linear, a spring settling on the end within the span (the Spring ease)"),
    ("noise", 1, 3, "noise(x[, y[, z]]): smooth noise in -1..1"),
    ("random", 1, 3, "random(seed): a fixed random number in 0..1 for that seed; random(seed, lo, hi)"),
    ("wiggle", 2, 4, "wiggle(freq, amp[, octaves, mult]): value plus smooth noise, about freq jitters a second, at most amp"),
    (
        "spring",
        3,
        5,
        "spring(start, from, to[, stiffness, damping]): a damped spring let go at time start from from towards to (stiffness 100, damping 10: rings a little and settles in about a second)",
    ),
    ("loop", 0, 1, "loop(\"cycle\"|\"pingpong\"|\"offset\"|\"continue\"): repeat the keys after the last one"),
    ("valueAt", 1, 1, "valueAt(time): this property's keyed value at another time"),
    ("velocity", 0, 0, "the keyed value's rate of change now, per second"),
    ("prop", 1, 2, "prop(id, \"name\"): another property's value now (prop(\"name\"): this object's)"),
    (
        "marker",
        1,
        3,
        "marker(\"name\"[, n[, \"case\"]]): the time of the Timeline marker of that name (the n-th, for a word said more than once; a narration word matches in any case unless \"case\" is given)",
    ),
    ("since", 1, 3, "since(\"name\"[, n[, \"case\"]]): seconds since that marker (negative before it; n and \"case\" as for marker)"),
    (
        "amp",
        0,
        2,
        "amp([\"track\"[, smooth]]): how loud the sound is now, 0 (silent) to 1 (its loudest): the whole mix, or \"voice\", \"sound\", \"music\"; smooth averages over that many seconds before (anim.audioEnvelope reads the levels)",
    ),
    ("propAt", 2, 3, "propAt(id, \"name\", time): another property's value at a time"),
];

/// The names an expression can read.
pub const NAMES: &[(&str, &str)] = &[
    ("t", "the time, seconds"),
    ("time", "the time, seconds"),
    ("value", "the property's value from its keys (or as drawn) at this time"),
    ("frame", "the frame number, t × fps"),
    ("fps", "frames per second"),
    ("duration", "the animation's length, seconds"),
    ("pi", "π"),
    ("tau", "2π, one full turn in radians"),
    ("e", "Euler's number"),
];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Var {
    T,
    Value,
    Frame,
    Fps,
    Duration,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Bin {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Pow,
    Lt,
    Le,
    Gt,
    Ge,
    Eq,
    Ne,
    And,
    Or,
}

fn truth(c: bool) -> f64 {
    if c { 1.0 } else { 0.0 }
}

impl Bin {
    fn apply(self, a: f64, b: f64) -> f64 {
        match self {
            Bin::Add => a + b,
            Bin::Sub => a - b,
            Bin::Mul => a * b,
            Bin::Div => a / b,
            // the remainder takes the divisor's sign, as in Python: (-1) % 3 is 2
            Bin::Rem => a - b * (a / b).floor(),
            Bin::Pow => a.powf(b),
            Bin::Lt => truth(a < b),
            Bin::Le => truth(a <= b),
            Bin::Gt => truth(a > b),
            Bin::Ge => truth(a >= b),
            Bin::Eq => truth(a == b),
            Bin::Ne => truth(a != b),
            Bin::And => {
                if a == 0.0 {
                    a
                } else {
                    b
                }
            }
            Bin::Or => {
                if a != 0.0 {
                    a
                } else {
                    b
                }
            }
        }
    }
}

/// A built-in function; its arguments are on the stack.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Func {
    Sin,
    Cos,
    Tan,
    Asin,
    Acos,
    Atan,
    Atan2,
    Sqrt,
    Abs,
    Sign,
    Floor,
    Ceil,
    Round,
    Exp,
    Ln,
    Log,
    Pow,
    Hypot,
    Min,
    Max,
    Clamp,
    Radians,
    Degrees,
    Lerp,
    Step,
    Smoothstep,
    Linear,
    Ease,
    EaseIn,
    EaseOut,
    EaseBack,
    EaseElastic,
    EaseBounce,
    EaseExpoIn,
    EaseExpoOut,
    EaseExpo,
    EaseSpring,
    Noise,
    Random,
    Wiggle,
    Spring,
    ValueAt,
    Velocity,
}

impl Func {
    fn of(name: &str) -> Option<Func> {
        Some(match name {
            "sin" => Func::Sin,
            "cos" => Func::Cos,
            "tan" => Func::Tan,
            "asin" => Func::Asin,
            "acos" => Func::Acos,
            "atan" => Func::Atan,
            "atan2" => Func::Atan2,
            "sqrt" => Func::Sqrt,
            "abs" => Func::Abs,
            "sign" => Func::Sign,
            "floor" => Func::Floor,
            "ceil" => Func::Ceil,
            "round" => Func::Round,
            "exp" => Func::Exp,
            "ln" => Func::Ln,
            "log" => Func::Log,
            "pow" => Func::Pow,
            "hypot" => Func::Hypot,
            "min" => Func::Min,
            "max" => Func::Max,
            "clamp" => Func::Clamp,
            "radians" => Func::Radians,
            "degrees" => Func::Degrees,
            "lerp" => Func::Lerp,
            "step" => Func::Step,
            "smoothstep" => Func::Smoothstep,
            "linear" => Func::Linear,
            "ease" => Func::Ease,
            "easeIn" => Func::EaseIn,
            "easeOut" => Func::EaseOut,
            "easeBack" => Func::EaseBack,
            "easeElastic" => Func::EaseElastic,
            "easeBounce" => Func::EaseBounce,
            "easeExpoIn" => Func::EaseExpoIn,
            "easeExpoOut" => Func::EaseExpoOut,
            "easeExpo" => Func::EaseExpo,
            "easeSpring" => Func::EaseSpring,
            "noise" => Func::Noise,
            "random" => Func::Random,
            "wiggle" => Func::Wiggle,
            "spring" => Func::Spring,
            "valueAt" => Func::ValueAt,
            "velocity" => Func::Velocity,
            _ => return None,
        })
    }

    /// Does its result depend on its arguments only (so a call on constants can be folded)?
    fn pure(self) -> bool {
        !matches!(self, Func::Random | Func::Wiggle | Func::Spring | Func::ValueAt | Func::Velocity)
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Op {
    Num(f64),
    Var(Var),
    Load(u8),
    Store(u8),
    Neg,
    Not,
    Bin(Bin),
    /// `a if c else b`: pops b, c and a.
    Select,
    Call(Func, u8),
    /// Another property now (a slot of `refs`).
    Ref(u16),
    /// Another property at a time popped from the stack.
    RefAt(u16),
    /// A marker's time (a slot of `markers`).
    Marker(u16),
    /// The time since a marker.
    Since(u16),
    /// A sound track's level (a slot of `amps`), smoothed over seconds popped from the stack.
    Amp(u16),
    Loop(LoopMode),
}

/// A compiled expression.
#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    ops: Vec<Op>,
    /// The properties it reads, in slot order.
    pub refs: Vec<Ref>,
    /// The markers it reads (name, occurrence from 1, matched in exact case), in slot order.
    pub markers: Vec<(String, u32, bool)>,
    /// The sound tracks whose level it reads (`amp`), in slot order.
    pub amps: Vec<String>,
    stack: usize,
}

/// What an expression reads from the document while it runs.
pub trait Host {
    /// The property `r` at time `t`, after its own keys and expression.
    fn read(&self, r: &Ref, t: f64) -> f64;
    /// This property's keyed value (before its expression) at time `t`.
    fn keyed(&self, t: f64) -> f64;
    /// The times of this property's first and last keys, if it has keys.
    fn key_span(&self) -> Option<(f64, f64)>;
    /// A number of its own for every object and property: seeds `wiggle` and `random`.
    fn seed(&self) -> u64;
    /// The time of the `n`-th marker (from 1) called `name`, if there is one (a narration word matching in any case).
    fn marker(&self, name: &str, n: u32) -> Option<f64> {
        let _ = (name, n);
        None
    }
    /// [`Host::marker`] with narration words matched in exact case too.
    fn marker_case(&self, name: &str, n: u32) -> Option<f64> {
        self.marker(name, n)
    }
    /// The level (0–1) of sound track `track` at `t`, averaged over the `smooth` seconds before, if its levels are
    /// known.
    fn amp(&self, track: &str, t: f64, smooth: f64) -> Option<f64> {
        let _ = (track, t, smooth);
        None
    }
}

/// The moment an expression is evaluated at.
#[derive(Clone, Copy, Debug)]
pub struct Moment {
    pub t: f64,
    /// The property's value from its keys (or as drawn).
    pub value: f64,
    pub fps: f64,
    pub duration: f64,
}

impl Program {
    /// Compile `src`.
    pub fn compile(src: &str) -> Result<Program, ExprError> {
        if src.len() > MAX_SOURCE {
            return Err(ExprError::new(format!("the expression is longer than {MAX_SOURCE} characters"), MAX_SOURCE));
        }
        let toks = lex(src)?;
        let mut p = Parser { toks, i: 0, ops: vec![], refs: vec![], markers: vec![], amps: vec![], locals: vec![], depth: 0 };
        p.program()?;
        let ops = fold(p.ops);
        let stack = max_stack(&ops);
        Ok(Program { ops, refs: p.refs, markers: p.markers, amps: p.amps, stack })
    }

    /// Its value at moment `m`. A result that isn't a finite number (a division by zero, the square root of a
    /// negative number) gives `None`: the property keeps its keyed value.
    pub fn eval(&self, m: &Moment, host: &dyn Host) -> Option<f64> {
        let mut st: Vec<f64> = Vec::with_capacity(self.stack);
        let mut locals = [0.0f64; MAX_LOCALS];
        for op in &self.ops {
            match op {
                Op::Num(x) => st.push(*x),
                Op::Var(v) => st.push(match v {
                    Var::T => m.t,
                    Var::Value => m.value,
                    Var::Frame => m.t * m.fps,
                    Var::Fps => m.fps,
                    Var::Duration => m.duration,
                }),
                Op::Load(i) => st.push(locals[*i as usize]),
                Op::Store(i) => locals[*i as usize] = st.pop()?,
                Op::Neg => {
                    let a = st.pop()?;
                    st.push(-a);
                }
                Op::Not => {
                    let a = st.pop()?;
                    st.push(truth(a == 0.0));
                }
                Op::Bin(b) => {
                    let y = st.pop()?;
                    let x = st.pop()?;
                    st.push(b.apply(x, y));
                }
                Op::Select => {
                    let b = st.pop()?;
                    let c = st.pop()?;
                    let a = st.pop()?;
                    st.push(if c != 0.0 { a } else { b });
                }
                Op::Call(f, n) => {
                    let at = st.len().checked_sub(*n as usize)?;
                    let v = call(*f, &st[at..], m, host);
                    st.truncate(at);
                    st.push(v);
                }
                Op::Ref(r) => st.push(host.read(&self.refs[*r as usize], m.t)),
                Op::RefAt(r) => {
                    let t = st.pop()?;
                    st.push(host.read(&self.refs[*r as usize], t));
                }
                Op::Loop(mode) => st.push(looped(*mode, m, host)),
                Op::Marker(k) | Op::Since(k) => {
                    let (name, n, case) = &self.markers[*k as usize];
                    let at = if *case { host.marker_case(name, *n) } else { host.marker(name, *n) }.unwrap_or(f64::NAN);
                    st.push(if matches!(op, Op::Since(_)) { m.t - at } else { at });
                }
                Op::Amp(k) => {
                    let smooth = st.pop()?;
                    // a sound whose levels aren't known is silent
                    st.push(host.amp(&self.amps[*k as usize], m.t, smooth.max(0.0)).unwrap_or(0.0));
                }
            }
        }
        st.pop().filter(|v| v.is_finite())
    }

    /// Is it a constant (its value never changes)?
    pub fn is_constant(&self) -> bool {
        matches!(self.ops.as_slice(), [Op::Num(_)])
    }
}

/// `x` mapped from `x0..x1` to `y0..y1` through the progress curve `f`, held outside the range.
fn remap(a: &[f64], f: fn(f64) -> f64) -> f64 {
    let (x, x0, x1, y0, y1) = match *a {
        [x, y0, y1] => (x, 0.0, 1.0, y0, y1),
        [x, x0, x1, y0, y1] => (x, x0, x1, y0, y1),
        _ => return f64::NAN,
    };
    if x1 == x0 {
        return if x < x0 { y0 } else { y1 };
    }
    let u = ((x - x0) / (x1 - x0)).clamp(0.0, 1.0);
    y0 + (y1 - y0) * f(u)
}

fn call(f: Func, a: &[f64], m: &Moment, host: &dyn Host) -> f64 {
    let arg = |k: usize| a.get(k).copied().unwrap_or(0.0);
    let (x, y, z) = (arg(0), arg(1), arg(2));
    match f {
        Func::Sin => x.sin(),
        Func::Cos => x.cos(),
        Func::Tan => x.tan(),
        Func::Asin => x.asin(),
        Func::Acos => x.acos(),
        Func::Atan => x.atan(),
        Func::Atan2 => x.atan2(y),
        Func::Sqrt => x.sqrt(),
        Func::Abs => x.abs(),
        Func::Sign => {
            if x > 0.0 {
                1.0
            } else if x < 0.0 {
                -1.0
            } else {
                0.0
            }
        }
        Func::Floor => x.floor(),
        Func::Ceil => x.ceil(),
        Func::Round => x.round(),
        Func::Exp => x.exp(),
        Func::Ln => x.ln(),
        Func::Log => {
            if a.len() == 2 {
                x.ln() / y.ln()
            } else {
                x.log10()
            }
        }
        Func::Pow => x.powf(y),
        Func::Hypot => x.hypot(y),
        Func::Min => a.iter().copied().fold(f64::INFINITY, f64::min),
        Func::Max => a.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        Func::Clamp => x.clamp(y.min(z), y.max(z)),
        Func::Radians => x.to_radians(),
        Func::Degrees => x.to_degrees(),
        Func::Lerp => x + (y - x) * z,
        Func::Step => truth(y >= x),
        Func::Smoothstep => {
            let u = if y == x { truth(z >= x) } else { ((z - x) / (y - x)).clamp(0.0, 1.0) };
            u * u * (3.0 - 2.0 * u)
        }
        Func::Linear => remap(a, |u| u),
        Func::Ease => remap(a, |u| u * u * (3.0 - 2.0 * u)),
        Func::EaseIn => remap(a, |u| u * u * (2.0 - u)),
        Func::EaseOut => remap(a, |u| {
            let w = 1.0 - u;
            1.0 - w * w * (2.0 - w)
        }),
        Func::EaseBack => remap(a, |u| crate::animation::Ease::Back(crate::animation::BACK).at(u)),
        Func::EaseElastic => remap(a, |u| crate::animation::Ease::Elastic { amplitude: 1.0, period: 0.3 }.at(u)),
        Func::EaseBounce => remap(a, |u| crate::animation::Ease::Bounce.at(u)),
        Func::EaseExpoIn => remap(a, |u| crate::animation::Ease::ExpoIn.at(u)),
        Func::EaseExpoOut => remap(a, |u| crate::animation::Ease::ExpoOut.at(u)),
        Func::EaseExpo => remap(a, |u| crate::animation::Ease::ExpoInOut.at(u)),
        Func::EaseSpring => remap(a, |u| crate::animation::Ease::Spring { stiffness: 100.0, damping: 10.0 }.at(u)),
        Func::Noise => match a.len() {
            1 => noise1(0, x),
            2 => noise3(x, y, 0.0),
            _ => noise3(x, y, z),
        },
        Func::Random => {
            let u = unit(mix(&[host.seed(), x.to_bits()]));
            if a.len() == 3 { y + (z - y) * u } else { u }
        }
        Func::Spring => {
            let (k, c) = (a.get(3).copied().unwrap_or(100.0).clamp(1e-6, 1e6), a.get(4).copied().unwrap_or(10.0).clamp(0.0, 1e6));
            if m.t <= x { y } else { z + (y - z) * crate::animation::spring_offset(m.t - x, k, c) }
        }
        Func::Wiggle => {
            let octaves = a.get(2).copied().unwrap_or(1.0);
            let mult = a.get(3).copied().unwrap_or(0.5);
            m.value + wiggle(host.seed(), x, y, octaves, mult, m.t)
        }
        Func::ValueAt => host.keyed(x),
        Func::Velocity => {
            const H: f64 = 1e-3;
            (host.keyed(m.t + H) - host.keyed(m.t - H)) / (2.0 * H)
        }
    }
}

/// `loop(mode)`: after the last key, the keys again.
fn looped(mode: LoopMode, m: &Moment, host: &dyn Host) -> f64 {
    let Some((t0, t1)) = host.key_span() else { return m.value };
    if m.t <= t1 {
        return m.value;
    }
    if mode == LoopMode::Continue {
        const H: f64 = 1e-3;
        let v1 = host.keyed(t1);
        let rate = (v1 - host.keyed(t1 - H)) / H;
        return v1 + rate * (m.t - t1);
    }
    let d = t1 - t0;
    if d <= 0.0 {
        return m.value;
    }
    let passes = ((m.t - t0) / d).floor();
    let phase = (m.t - t0) - passes * d;
    match mode {
        LoopMode::PingPong if passes.rem_euclid(2.0) == 1.0 => host.keyed(t1 - phase),
        LoopMode::Offset => host.keyed(t0 + phase) + (host.keyed(t1) - host.keyed(t0)) * passes,
        _ => host.keyed(t0 + phase),
    }
}

// ---------------------------------------------------------------- deterministic hashing and noise

/// SplitMix64's finaliser: mixes the bits of a 64-bit number thoroughly.
pub fn hash64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// Several seeds as one.
pub fn mix(parts: &[u64]) -> u64 {
    parts.iter().fold(0x2545_f491_4f6c_dd1d, |h, p| hash64(h ^ hash64(*p)))
}

/// A seed as a number in [0, 1).
pub fn unit(seed: u64) -> f64 {
    (hash64(seed) >> 11) as f64 / (1u64 << 53) as f64
}

/// 6u⁵ − 15u⁴ + 10u³: 0 to 1 with zero first and second derivatives at both ends.
fn fade(u: f64) -> f64 {
    u * u * u * (u * (u * 6.0 - 15.0) + 10.0)
}

/// Smooth one-dimensional value noise in [-1, 1]: a random value at each whole number, blended between neighbours
/// by [`fade`], so the noise has no kinks.
pub fn noise1(seed: u64, x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let i = x.floor();
    let u = fade(x - i);
    let i = i as i64;
    let at = |k: i64| unit(seed ^ hash64(k as u64)) * 2.0 - 1.0;
    let (a, b) = (at(i), at(i.wrapping_add(1)));
    a + (b - a) * u
}

/// Smooth three-dimensional value noise in [-1, 1].
pub fn noise3(x: f64, y: f64, z: f64) -> f64 {
    if !(x.is_finite() && y.is_finite() && z.is_finite()) {
        return 0.0;
    }
    let (fx, fy, fz) = (x.floor(), y.floor(), z.floor());
    let (u, v, w) = (fade(x - fx), fade(y - fy), fade(z - fz));
    let (ix, iy, iz) = (fx as i64, fy as i64, fz as i64);
    let g = |dx: i64, dy: i64, dz: i64| unit(mix(&[ix.wrapping_add(dx) as u64, iy.wrapping_add(dy) as u64, iz.wrapping_add(dz) as u64])) * 2.0 - 1.0;
    let l = |a: f64, b: f64, t: f64| a + (b - a) * t;
    let x00 = l(g(0, 0, 0), g(1, 0, 0), u);
    let x10 = l(g(0, 1, 0), g(1, 1, 0), u);
    let x01 = l(g(0, 0, 1), g(1, 0, 1), u);
    let x11 = l(g(0, 1, 1), g(1, 1, 1), u);
    l(l(x00, x10, v), l(x01, x11, v), w)
}

/// The wiggle offset at time `t`: the sum over octaves k of amp·multᵏ·noise(freq·2ᵏ·t). With one octave it stays
/// within ±amp.
pub fn wiggle(seed: u64, freq: f64, amp: f64, octaves: f64, mult: f64, t: f64) -> f64 {
    let octaves = if octaves.is_finite() { octaves.clamp(1.0, 16.0) as usize } else { 1 };
    let (mut a, mut f, mut sum) = (amp, freq, 0.0);
    for k in 0..octaves {
        let s = mix(&[seed, k as u64]);
        // each octave starts at a phase of its own, so the octaves don't share lattice points
        sum += a * noise1(s, f * t + unit(s) * 1000.0);
        a *= mult;
        f *= 2.0;
    }
    sum
}

// ---------------------------------------------------------------- lexer

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Num(f64),
    Ident(String),
    Str(String),
    Op(&'static str),
    /// The end of a line (outside brackets) or `;`.
    End,
}

fn lex(src: &str) -> Result<Vec<(Tok, usize)>, ExprError> {
    const OPS: [&str; 19] = ["**", "<=", ">=", "==", "!=", "+", "-", "*", "/", "%", "<", ">", "(", ")", ",", "=", "[", "]", "!"];
    let b = src.as_bytes();
    let mut out = vec![];
    let (mut i, mut depth) = (0usize, 0usize);
    while i < b.len() {
        let c = b[i];
        match c {
            b' ' | b'\t' | b'\r' => i += 1,
            b'\n' | b';' => {
                if depth == 0 || c == b';' {
                    out.push((Tok::End, i));
                }
                i += 1;
            }
            b'#' => {
                while i < b.len() && b[i] != b'\n' {
                    i += 1;
                }
            }
            b'0'..=b'9' | b'.' => {
                let s = i;
                while i < b.len() && (b[i].is_ascii_digit() || b[i] == b'.' || b[i] == b'_') {
                    i += 1;
                }
                if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
                    let mut j = i + 1;
                    if j < b.len() && (b[j] == b'+' || b[j] == b'-') {
                        j += 1;
                    }
                    if j < b.len() && b[j].is_ascii_digit() {
                        i = j;
                        while i < b.len() && b[i].is_ascii_digit() {
                            i += 1;
                        }
                    }
                }
                let v: f64 = src[s..i].replace('_', "").parse().map_err(|_| ExprError::new(format!("`{}` is not a number", &src[s..i]), s))?;
                out.push((Tok::Num(v), s));
            }
            b'"' | b'\'' => {
                let s = i;
                i += 1;
                let start = i;
                while i < b.len() && b[i] != c && b[i] != b'\n' {
                    i += 1;
                }
                if i >= b.len() || b[i] != c {
                    return Err(ExprError::new("this text has no closing quote", s));
                }
                out.push((Tok::Str(src[start..i].to_string()), s));
                i += 1;
            }
            c if c.is_ascii_alphabetic() || c == b'_' => {
                let s = i;
                while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                    i += 1;
                }
                out.push((Tok::Ident(src[s..i].to_string()), s));
            }
            _ => {
                let rest = &src[i..];
                let Some(op) = OPS.iter().find(|o| rest.starts_with(**o)) else {
                    let ch = rest.chars().next().unwrap_or('?');
                    return Err(ExprError::new(format!("`{ch}` isn't part of the language"), i));
                };
                match *op {
                    "(" | "[" => depth += 1,
                    ")" | "]" => depth = depth.saturating_sub(1),
                    _ => {}
                }
                out.push((Tok::Op(op), i));
                i += op.len();
            }
        }
    }
    out.push((Tok::End, src.len()));
    Ok(out)
}

// ---------------------------------------------------------------- parser: precedence climbing straight to stack code

struct Parser {
    toks: Vec<(Tok, usize)>,
    i: usize,
    ops: Vec<Op>,
    refs: Vec<Ref>,
    markers: Vec<(String, u32, bool)>,
    amps: Vec<String>,
    locals: Vec<String>,
    depth: usize,
}

/// A call's argument: code for a number (from this op on) or text.
enum Arg {
    Code(usize, usize),
    Text(String, usize),
}

impl Arg {
    fn at(&self) -> usize {
        match self {
            Arg::Code(_, a) | Arg::Text(_, a) => *a,
        }
    }
}

impl Parser {
    fn peek(&self) -> &Tok {
        &self.toks[self.i.min(self.toks.len() - 1)].0
    }

    fn at(&self) -> usize {
        self.toks[self.i.min(self.toks.len() - 1)].1
    }

    fn done(&self) -> bool {
        self.i >= self.toks.len() - 1
    }

    fn next(&mut self) -> Tok {
        let t = self.peek().clone();
        self.i = (self.i + 1).min(self.toks.len());
        t
    }

    fn is_op(&self, op: &str) -> bool {
        matches!(self.peek(), Tok::Op(o) if *o == op)
    }

    fn is_word(&self, w: &str) -> bool {
        matches!(self.peek(), Tok::Ident(s) if s == w)
    }

    fn expect(&mut self, op: &str) -> Result<(), ExprError> {
        if self.is_op(op) {
            self.i += 1;
            Ok(())
        } else {
            Err(ExprError::new(format!("expected `{op}`"), self.at()))
        }
    }

    fn program(&mut self) -> Result<(), ExprError> {
        let mut has_result = false;
        loop {
            while matches!(self.peek(), Tok::End) && !self.done() {
                self.i += 1;
            }
            if self.done() {
                break;
            }
            if has_result {
                return Err(ExprError::new("only the last line may be a bare value; name the others (`u = …`)", self.at()));
            }
            // `name = …` names a value for the lines after it
            let assign = matches!(self.peek(), Tok::Ident(_)) && matches!(self.toks.get(self.i + 1), Some((Tok::Op("="), _)));
            if assign {
                let at = self.at();
                let Tok::Ident(name) = self.next() else { return Err(ExprError::new("expected a name", at)) };
                if is_reserved(&name) {
                    return Err(ExprError::new(format!("`{name}` is a built-in name and can't be set"), at));
                }
                self.i += 1; // the `=`
                self.expr()?;
                let slot = match self.locals.iter().position(|l| *l == name) {
                    Some(k) => k,
                    None if self.locals.len() < MAX_LOCALS => {
                        self.locals.push(name);
                        self.locals.len() - 1
                    }
                    None => return Err(ExprError::new("too many names", at)),
                };
                self.ops.push(Op::Store(slot as u8));
            } else {
                self.expr()?;
                has_result = true;
            }
            if !matches!(self.peek(), Tok::End) {
                return Err(ExprError::new("unexpected text after the end of the expression", self.at()));
            }
        }
        if !has_result {
            return Err(ExprError::new("the expression has no result: its last line must be a value", self.at()));
        }
        Ok(())
    }

    fn nest(&mut self, f: impl FnOnce(&mut Self) -> Result<(), ExprError>) -> Result<(), ExprError> {
        self.depth += 1;
        if self.depth > MAX_NESTING {
            return Err(ExprError::new("the expression nests too deeply", self.at()));
        }
        let r = f(self);
        self.depth -= 1;
        r
    }

    /// One whole expression: `a if c else b` binds loosest. A chain `a if c else b if d else e` is read in a loop
    /// rather than by recursion, so a long piecewise expression (a camera with a hundred moves) doesn't count as
    /// nesting.
    fn expr(&mut self) -> Result<(), ExprError> {
        self.nest(|p| {
            p.or()?;
            let mut selects = 0usize;
            while p.is_word("if") {
                p.i += 1;
                p.or()?;
                if !p.is_word("else") {
                    return Err(ExprError::new("expected `else`", p.at()));
                }
                p.i += 1;
                p.or()?;
                selects += 1;
            }
            // `a c b d e` + two selects = a if c else (b if d else e): the chain groups to the right, as in Python
            p.ops.extend(std::iter::repeat_n(Op::Select, selects));
            Ok(())
        })
    }

    fn or(&mut self) -> Result<(), ExprError> {
        self.and()?;
        while self.is_word("or") {
            self.i += 1;
            self.and()?;
            self.ops.push(Op::Bin(Bin::Or));
        }
        Ok(())
    }

    fn and(&mut self) -> Result<(), ExprError> {
        self.not()?;
        while self.is_word("and") {
            self.i += 1;
            self.not()?;
            self.ops.push(Op::Bin(Bin::And));
        }
        Ok(())
    }

    fn not(&mut self) -> Result<(), ExprError> {
        if self.is_word("not") || self.is_op("!") {
            self.i += 1;
            self.nest(|p| p.not())?;
            self.ops.push(Op::Not);
            return Ok(());
        }
        self.cmp()
    }

    fn cmp(&mut self) -> Result<(), ExprError> {
        self.sum()?;
        loop {
            let b = match self.peek() {
                Tok::Op("<") => Bin::Lt,
                Tok::Op("<=") => Bin::Le,
                Tok::Op(">") => Bin::Gt,
                Tok::Op(">=") => Bin::Ge,
                Tok::Op("==") => Bin::Eq,
                Tok::Op("!=") => Bin::Ne,
                _ => return Ok(()),
            };
            self.i += 1;
            self.sum()?;
            self.ops.push(Op::Bin(b));
        }
    }

    fn sum(&mut self) -> Result<(), ExprError> {
        self.term()?;
        loop {
            let b = match self.peek() {
                Tok::Op("+") => Bin::Add,
                Tok::Op("-") => Bin::Sub,
                _ => return Ok(()),
            };
            self.i += 1;
            self.term()?;
            self.ops.push(Op::Bin(b));
        }
    }

    fn term(&mut self) -> Result<(), ExprError> {
        self.unary()?;
        loop {
            let b = match self.peek() {
                Tok::Op("*") => Bin::Mul,
                Tok::Op("/") => Bin::Div,
                Tok::Op("%") => Bin::Rem,
                _ => return Ok(()),
            };
            self.i += 1;
            self.unary()?;
            self.ops.push(Op::Bin(b));
        }
    }

    /// `-x` binds looser than `**`, as in Python: -2 ** 2 is -4.
    fn unary(&mut self) -> Result<(), ExprError> {
        if self.is_op("-") || self.is_op("+") {
            let neg = self.is_op("-");
            self.i += 1;
            self.nest(|p| p.unary())?;
            if neg {
                self.ops.push(Op::Neg);
            }
            return Ok(());
        }
        self.power()
    }

    fn power(&mut self) -> Result<(), ExprError> {
        self.atom()?;
        if self.is_op("**") {
            self.i += 1;
            // right-associative, and the exponent may carry a sign: 2 ** -1
            self.nest(|p| p.unary())?;
            self.ops.push(Op::Bin(Bin::Pow));
        }
        Ok(())
    }

    fn atom(&mut self) -> Result<(), ExprError> {
        let at = self.at();
        match self.next() {
            Tok::Num(v) => self.ops.push(Op::Num(v)),
            Tok::Op("(") => {
                self.expr()?;
                self.expect(")")?;
            }
            Tok::Ident(name) if self.is_op("(") => {
                self.i += 1;
                self.call(&name, at)?;
            }
            Tok::Ident(name) => {
                if let Some(k) = self.locals.iter().position(|l| *l == name) {
                    self.ops.push(Op::Load(k as u8));
                    return Ok(());
                }
                self.ops.push(match name.as_str() {
                    "t" | "time" => Op::Var(Var::T),
                    "value" => Op::Var(Var::Value),
                    "frame" => Op::Var(Var::Frame),
                    "fps" => Op::Var(Var::Fps),
                    "duration" => Op::Var(Var::Duration),
                    "pi" => Op::Num(std::f64::consts::PI),
                    "tau" => Op::Num(std::f64::consts::TAU),
                    "e" => Op::Num(std::f64::consts::E),
                    "true" | "True" => Op::Num(1.0),
                    "false" | "False" => Op::Num(0.0),
                    _ if FUNCTIONS.iter().any(|f| f.0 == name) => {
                        return Err(ExprError::new(format!("`{name}` is a function: call it, `{name}(…)`"), at));
                    }
                    _ => return Err(ExprError::new(format!("unknown name `{name}`"), at)),
                });
            }
            Tok::Str(_) => return Err(ExprError::new("text is only allowed as a property name or a loop mode", at)),
            Tok::End => return Err(ExprError::new("the expression ends too early", at)),
            Tok::Op(o) => return Err(ExprError::new(format!("unexpected `{o}`"), at)),
        }
        Ok(())
    }

    /// The arguments up to the closing bracket, in order.
    fn args(&mut self) -> Result<Vec<Arg>, ExprError> {
        let mut out = vec![];
        if self.is_op(")") {
            self.i += 1;
            return Ok(out);
        }
        loop {
            let at = self.at();
            if let Tok::Str(s) = self.peek().clone() {
                self.i += 1;
                out.push(Arg::Text(s, at));
            } else {
                let mark = self.ops.len();
                self.expr()?;
                out.push(Arg::Code(mark, at));
            }
            if self.is_op(",") {
                self.i += 1;
                continue;
            }
            self.expect(")")?;
            return Ok(out);
        }
    }

    fn call(&mut self, name: &str, at: usize) -> Result<(), ExprError> {
        let args = self.args()?;
        let (lo, hi) =
            FUNCTIONS.iter().find(|f| f.0 == name).map(|f| (f.1, f.2)).ok_or_else(|| ExprError::new(format!("unknown function `{name}`"), at))?;
        if args.len() < lo || args.len() > hi {
            let want = if lo == hi { format!("{lo}") } else { format!("{lo} to {hi}") };
            return Err(ExprError::new(format!("`{name}` takes {want} argument{}", if hi == 1 { "" } else { "s" }), at));
        }
        match name {
            "loop" => {
                let mode = match args.first() {
                    None => LoopMode::Cycle,
                    Some(Arg::Text(s, a)) => {
                        LoopMode::parse(s).ok_or_else(|| ExprError::new(format!("loop mode `{s}`: cycle, pingpong, offset or continue"), *a))?
                    }
                    Some(Arg::Code(_, a)) => {
                        return Err(ExprError::new("the loop mode is text: \"cycle\", \"pingpong\", \"offset\" or \"continue\"", *a));
                    }
                };
                self.ops.push(Op::Loop(mode));
            }
            "prop" | "propAt" => self.reference(name, &args, at)?,
            "amp" => {
                let (track, smooth) = match args.as_slice() {
                    [] => ("all".to_string(), None),
                    [Arg::Text(t, _)] => (t.clone(), None),
                    [Arg::Text(t, _), Arg::Code(mark, _)] => (t.clone(), Some(*mark)),
                    [Arg::Code(_, a), ..] | [_, Arg::Text(_, a)] => {
                        return Err(ExprError::new(
                            "`amp` takes a track's name as text (\"voice\", \"sound\", \"music\"), then seconds to smooth over",
                            *a,
                        ));
                    }
                    _ => return Err(ExprError::new("`amp` takes at most a track and a smoothing time", at)),
                };
                if smooth.is_none() {
                    self.ops.push(Op::Num(0.0));
                }
                let slot = match self.amps.iter().position(|x| *x == track) {
                    Some(k) => k,
                    None => {
                        self.amps.push(track);
                        self.amps.len() - 1
                    }
                };
                self.ops.push(Op::Amp(slot as u16));
            }
            "marker" | "since" => {
                let Some(Arg::Text(label, _)) = args.first() else {
                    return Err(ExprError::new(format!("`{name}` takes a marker's name as text, e.g. {name}(\"intro\")"), at));
                };
                let case = match args.get(2) {
                    None => false,
                    Some(Arg::Text(t, _)) if t == "case" => true,
                    Some(a) => {
                        return Err(ExprError::new(
                            format!("the third argument of `{name}` is \"case\" (match a narration word's case exactly)"),
                            a.at(),
                        ));
                    }
                };
                let n = match args.get(1) {
                    None => 1,
                    Some(Arg::Code(mark, a)) => match self.ops[*mark..] {
                        [Op::Num(v)] if v >= 1.0 && v.fract() == 0.0 && v <= f64::from(u32::MAX) => v as u32,
                        _ => return Err(ExprError::new("which occurrence is a whole number written out (1, 2, …)", *a)),
                    },
                    Some(Arg::Text(_, a)) => return Err(ExprError::new("which occurrence is a number", *a)),
                };
                if let Some(Arg::Code(mark, _)) = args.get(1) {
                    self.ops.truncate(*mark);
                }
                let key = (label.clone(), n, case);
                let slot = match self.markers.iter().position(|x| *x == key) {
                    Some(k) => k,
                    None => {
                        self.markers.push(key);
                        self.markers.len() - 1
                    }
                };
                self.ops.push(if name == "marker" { Op::Marker(slot as u16) } else { Op::Since(slot as u16) });
            }
            _ => {
                if let Some(a) = args.iter().find(|a| matches!(a, Arg::Text(..))) {
                    return Err(ExprError::new(format!("`{name}` takes numbers, not text"), a.at()));
                }
                let f = Func::of(name).ok_or_else(|| ExprError::new(format!("unknown function `{name}`"), at))?;
                if matches!(f, Func::Linear | Func::Ease | Func::EaseIn | Func::EaseOut) && args.len() == 4 {
                    return Err(ExprError::new(format!("`{name}` takes 3 arguments (x, y0, y1) or 5 (x, x0, x1, y0, y1)"), at));
                }
                self.ops.push(Op::Call(f, args.len() as u8));
            }
        }
        Ok(())
    }

    /// `prop(id, "name")`, `prop("name")`, `propAt(id, "name", time)` or `propAt("name", time)`.
    fn reference(&mut self, name: &str, args: &[Arg], at: usize) -> Result<(), ExprError> {
        let (node, prop_arg, rest) = match args.first() {
            Some(Arg::Text(..)) => (None, &args[0], &args[1..]),
            Some(Arg::Code(mark, a)) => {
                // the id's code runs up to the next argument's code
                let end = args[1..].iter().find_map(|a| if let Arg::Code(m, _) = a { Some(*m) } else { None }).unwrap_or(self.ops.len());
                let id = match self.ops[*mark..end] {
                    [Op::Num(v)] if v >= 0.0 && v.fract() == 0.0 => v as u64,
                    _ => return Err(ExprError::new("the object id must be a whole number written out (e.g. 12)", *a)),
                };
                let Some(p) = args.get(1) else {
                    return Err(ExprError::new(format!("`{name}` needs a property name: {name}({id}, \"x\")"), at));
                };
                (Some(id), p, &args[2..])
            }
            None => return Err(ExprError::new(format!("`{name}` needs a property"), at)),
        };
        let Arg::Text(prop, pa) = prop_arg else {
            return Err(ExprError::new("the property name is text, e.g. \"x\"", prop_arg.at()));
        };
        let timed = name == "propAt";
        if rest.len() != usize::from(timed) {
            return Err(ExprError::new(if timed { "`propAt` needs a time after the property" } else { "`prop` takes an object and a property" }, at));
        }
        if let Some(Arg::Text(_, a)) = rest.first() {
            return Err(ExprError::new("the time is a number", *a));
        }
        if !crate::animation::Prop::parse(prop).is_some_and(|p| !p.is_color()) {
            return Err(ExprError::new(
                format!("`{prop}` isn't a number property (x, y, rotation, scale, scaleX, scaleY, opacity, strokeWidth or effect:<id>:<param>)"),
                *pa,
            ));
        }
        // the id lives in the reference, not on the stack: drop its constant, keep the time's code after it
        if node.is_some()
            && let Some(Arg::Code(mark, _)) = args.first()
        {
            self.ops.remove(*mark);
        }
        let r = Ref { node, prop: prop.clone() };
        let slot = match self.refs.iter().position(|x| *x == r) {
            Some(k) => k,
            None => {
                self.refs.push(r);
                self.refs.len() - 1
            }
        };
        self.ops.push(if timed { Op::RefAt(slot as u16) } else { Op::Ref(slot as u16) });
        Ok(())
    }
}

fn is_reserved(name: &str) -> bool {
    NAMES.iter().any(|n| n.0 == name)
        || FUNCTIONS.iter().any(|f| f.0 == name)
        || matches!(name, "if" | "else" | "and" | "or" | "not" | "true" | "false" | "True" | "False")
}

/// How deep the stack gets.
fn max_stack(ops: &[Op]) -> usize {
    let (mut d, mut top) = (0isize, 0isize);
    for op in ops {
        d += match op {
            Op::Num(_) | Op::Var(_) | Op::Load(_) | Op::Ref(_) | Op::Loop(_) | Op::Marker(_) | Op::Since(_) => 1,
            Op::Store(_) | Op::Bin(_) => -1,
            Op::Neg | Op::Not | Op::RefAt(_) | Op::Amp(_) => 0,
            Op::Select => -2,
            Op::Call(_, n) => 1 - *n as isize,
        };
        top = top.max(d);
    }
    top.max(1) as usize
}

/// Constant folding: an operator or a pure function on constants becomes its value.
fn fold(ops: Vec<Op>) -> Vec<Op> {
    struct NoHost;
    impl Host for NoHost {
        fn read(&self, _: &Ref, _: f64) -> f64 {
            f64::NAN
        }
        fn keyed(&self, _: f64) -> f64 {
            f64::NAN
        }
        fn key_span(&self) -> Option<(f64, f64)> {
            None
        }
        fn seed(&self) -> u64 {
            0
        }
    }
    fn num(o: &Op) -> Option<f64> {
        if let Op::Num(v) = o { Some(*v) } else { None }
    }
    let m = Moment { t: 0.0, value: 0.0, fps: 30.0, duration: 0.0 };
    let mut out: Vec<Op> = Vec::with_capacity(ops.len());
    for op in ops {
        let n = out.len();
        let folded = match &op {
            Op::Neg => out.last().and_then(num).map(|a| (1, -a)),
            Op::Not => out.last().and_then(num).map(|a| (1, truth(a == 0.0))),
            Op::Bin(b) if n >= 2 => num(&out[n - 2]).zip(num(&out[n - 1])).map(|(x, y)| (2, b.apply(x, y))),
            Op::Select if n >= 3 => match (num(&out[n - 3]), num(&out[n - 2]), num(&out[n - 1])) {
                (Some(a), Some(c), Some(b)) => Some((3, if c != 0.0 { a } else { b })),
                _ => None,
            },
            Op::Call(f, k) if f.pure() && n >= *k as usize => {
                let k = *k as usize;
                let args: Option<Vec<f64>> = out[n - k..].iter().map(num).collect();
                args.map(|a| (k, call(*f, &a, &m, &NoHost)))
            }
            _ => None,
        };
        match folded {
            Some((k, v)) if v.is_finite() => {
                out.truncate(n - k);
                out.push(Op::Num(v));
            }
            _ => out.push(op),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Keys 0 → 10 over 0–1 s; object 7's x is 10·t; this object's y is −1.
    struct Keys;

    impl Host for Keys {
        fn read(&self, r: &Ref, t: f64) -> f64 {
            match (r.node, r.prop.as_str()) {
                (Some(7), "x") => 10.0 * t,
                (None, "y") => -1.0,
                _ => 0.0,
            }
        }
        fn keyed(&self, t: f64) -> f64 {
            10.0 * t.clamp(0.0, 1.0)
        }
        fn key_span(&self) -> Option<(f64, f64)> {
            Some((0.0, 1.0))
        }
        fn seed(&self) -> u64 {
            42
        }
        fn marker(&self, name: &str, n: u32) -> Option<f64> {
            match (name, n) {
                ("drop", 1) => Some(2.0),
                ("drop", 2) => Some(5.0),
                _ => None,
            }
        }
        fn amp(&self, track: &str, t: f64, smooth: f64) -> Option<f64> {
            match track {
                "all" => Some((t / 4.0).clamp(0.0, 1.0)),
                "voice" => Some(if smooth > 0.0 { 0.25 } else { 0.5 }),
                _ => None,
            }
        }
    }

    #[test]
    fn amp_reads_a_tracks_level() {
        assert_eq!(at("amp()", 2.0), Some(0.5));
        assert_eq!(at("100 * amp('voice')", 0.0), Some(50.0));
        assert_eq!(at("amp('voice', 0.2)", 0.0), Some(0.25), "smoothed");
        assert_eq!(at("amp('music')", 1.0), Some(0.0), "no levels: silent");
        let p = Program::compile("amp() + amp('voice', 0.1) + amp()").unwrap();
        assert_eq!(p.amps, vec!["all".to_string(), "voice".to_string()]);
        for (bad, says) in [("amp(1)", "track's name"), ("amp('a', 'b')", "track's name"), ("amp('a', 1, 2)", "takes 0 to 2")] {
            let e = Program::compile(bad).unwrap_err();
            assert!(e.describe(bad).contains(says), "{bad}: {}", e.describe(bad));
        }
    }

    #[test]
    fn a_long_piecewise_expression_compiles_and_runs() {
        // 400 eased moves, one `… if t < … else` per move: about 30 kB, far past the old 4,096-byte cap, and a chain
        // that long must not count as 400 levels of nesting
        let n = 400;
        let mut src = String::new();
        for k in 0..n {
            src += &format!("ease(t, {k}, {k}.5, {k}, {}) if t < {k}.5 else ", k + 1);
        }
        src += &format!("{n}");
        assert!(src.len() > 4 * 4096, "{}", src.len());
        let p = Program::compile(&src).unwrap_or_else(|e| panic!("{}", e.describe(&src)));
        let m = |t: f64| Moment { t, value: 0.0, fps: 30.0, duration: 500.0 };
        assert_eq!(p.eval(&m(57.25), &Keys), Some(57.5), "inside move 57, halfway");
        assert_eq!(p.eval(&m(57.75), &Keys), Some(58.0), "between moves 57 and 58 the next move's start holds");
        assert_eq!(p.eval(&m(999.0), &Keys), Some(n as f64), "after the last move");
        assert_eq!(at("1 if t < 1 else 2 if t < 2 else 3", 1.5), Some(2.0), "the chain groups to the right");
        assert_eq!(at("(1 if t < 1 else 2) if t < 2 else 3", 0.5), Some(1.0));
        // the largest accepted text of the most expensive kind still compiles quickly
        let mut worst = String::new();
        for k in 1.. {
            let term = format!("prop({k}, 'x') + ");
            if worst.len() + term.len() + 1 > MAX_SOURCE {
                break;
            }
            worst += &term;
        }
        worst += "0";
        assert!(worst.len() <= MAX_SOURCE);
        let start = std::time::Instant::now();
        let p = Program::compile(&worst).unwrap_or_else(|e| panic!("{}", e.describe(&worst)));
        assert!(p.refs.len() > 3000, "{}", p.refs.len());
        assert!(start.elapsed().as_secs_f64() < 5.0, "compiling took {:?}", start.elapsed());
    }

    fn at(src: &str, t: f64) -> Option<f64> {
        let p = Program::compile(src).unwrap_or_else(|e| panic!("{src}: {}", e.describe(src)));
        p.eval(&Moment { t, value: Keys.keyed(t), fps: 30.0, duration: 4.0 }, &Keys)
    }

    #[test]
    fn arithmetic_follows_python() {
        assert_eq!(at("1 + 2 * 3", 0.0), Some(7.0));
        assert_eq!(at("-2 ** 2", 0.0), Some(-4.0));
        assert_eq!(at("2 ** 3 ** 2", 0.0), Some(512.0));
        assert_eq!(at("2 ** -1", 0.0), Some(0.5));
        assert_eq!(at("-1 % 3", 0.0), Some(2.0));
        assert_eq!(at("(1 + 2) * 3", 0.0), Some(9.0));
        assert_eq!(at("1_000 + 1e3", 0.0), Some(2000.0));
        assert_eq!(at("1 < 2 and 3 or 4", 0.0), Some(3.0));
        assert_eq!(at("0 and 5", 0.0), Some(0.0));
        assert_eq!(at("not 0", 0.0), Some(1.0));
        assert_eq!(at("10 if t > 1 else 20", 2.0), Some(10.0));
        assert_eq!(at("10 if t > 1 else 20", 0.5), Some(20.0));
        assert_eq!(at("t / 0", 1.0), None, "not finite: the keyed value stays");
    }

    #[test]
    fn names_lines_and_comments() {
        assert_eq!(at("value * 2", 0.5), Some(10.0));
        assert_eq!(at("frame", 2.0), Some(60.0));
        assert_eq!(at("u = t * 2  # twice\nv = u + 1; v * 10", 1.0), Some(30.0));
        assert_eq!(at("max(\n  1,\n  5,\n  3)", 0.0), Some(5.0));
        assert!((at("tau / pi", 0.0).unwrap() - 2.0).abs() < 1e-12);
    }

    #[test]
    fn remaps_and_eases() {
        assert_eq!(at("linear(t, 1, 3, 0, 100)", 2.0), Some(50.0));
        assert_eq!(at("linear(t, 1, 3, 0, 100)", 5.0), Some(100.0));
        assert_eq!(at("linear(0.25, 0, 8)", 0.0), Some(2.0));
        assert_eq!(at("ease(t, 0, 1, 0, 1)", 0.5), Some(0.5));
        assert!(at("easeIn(t, 0, 1, 0, 1)", 0.25).unwrap() < 0.25);
        assert!(at("easeOut(t, 0, 1, 0, 1)", 0.25).unwrap() > 0.25);
        assert_eq!(at("clamp(5, 3, 0)", 0.0), Some(3.0));
        assert_eq!(at("smoothstep(0, 2, 1)", 0.0), Some(0.5));
        assert!(at("easeBack(t, 0, 1, 0, 100)", 0.8).unwrap() > 100.0, "past the end");
        assert_eq!(at("easeBounce(t, 0, 1, 0, 100)", 1.0), Some(100.0));
        assert!((at("easeSpring(t, 0, 1, 0, 100)", 1.0).unwrap() - 100.0).abs() < 1e-9);
        assert_eq!(at("step(1, t)", 0.5), Some(0.0));
        assert_eq!(at("step(1, t)", 1.0), Some(1.0));
    }

    /// spring(start, from, to): at from until start, then rings past to and settles on it.
    #[test]
    fn springs_ring_and_settle() {
        assert_eq!(at("spring(1, 0, 100)", 0.5), Some(0.0));
        let peak = (0..200).map(|k| at("spring(0, 0, 100)", f64::from(k) / 100.0).unwrap()).fold(f64::MIN, f64::max);
        // ζ = 0.5: the first overshoot is e^(−πζ/√(1−ζ²)) ≈ 16.3 % past the target
        assert!((peak - 116.3).abs() < 0.2, "{peak}");
        assert!((at("spring(0, 0, 100)", 3.0).unwrap() - 100.0).abs() < 0.01);
        // critically damped (damping 2√k): no overshoot
        let over = (0..300).map(|k| at("spring(0, 0, 100, 100, 20)", f64::from(k) / 100.0).unwrap()).fold(f64::MIN, f64::max);
        assert!(over <= 100.0 + 1e-9, "{over}");
    }

    #[test]
    fn loops_repeat_the_keys() {
        assert_eq!(at("loop()", 1.25), Some(2.5));
        assert_eq!(at("loop(\"cycle\")", 2.5), Some(5.0));
        assert_eq!(at("loop('pingpong')", 1.25), Some(7.5));
        assert_eq!(at("loop('pingpong')", 2.25), Some(2.5));
        assert_eq!(at("loop('offset')", 1.25), Some(12.5));
        assert!((at("loop('continue')", 2.0).unwrap() - 20.0).abs() < 1e-6);
        assert_eq!(at("loop()", 0.5), Some(5.0), "before the last key: the keys themselves");
    }

    #[test]
    fn references_are_resolved_when_compiled() {
        let src = "prop(7, \"x\") + propAt(7, 'x', t * 2) + prop('y')";
        let p = Program::compile(src).unwrap();
        assert_eq!(p.refs, vec![Ref { node: Some(7), prop: "x".into() }, Ref { node: None, prop: "y".into() }]);
        assert_eq!(at(src, 1.0), Some(10.0 + 20.0 - 1.0));
        assert_eq!(at("propAt('y', 3)", 1.0), Some(-1.0));
        assert!((at("valueAt(0.5) + velocity()", 0.2).unwrap() - 15.0).abs() < 1e-9);
    }

    #[test]
    fn markers_give_times_and_time_since() {
        assert_eq!(at("marker('drop')", 0.0), Some(2.0));
        assert_eq!(at("since('drop')", 3.5), Some(1.5));
        assert_eq!(at("since('drop', 2)", 3.5), Some(-1.5));
        assert_eq!(at("linear(since('drop'), 0, 1, 0, 100)", 2.5), Some(50.0));
        assert_eq!(at("marker('nowhere')", 1.0), None, "a missing marker: the keyed value stays");
        let p = Program::compile("since('drop') + marker('drop') + marker('drop', 2)").unwrap();
        assert_eq!(p.markers, vec![("drop".to_string(), 1, false), ("drop".to_string(), 2, false)]);
        let p = Program::compile("since('Drop', 1, 'case')").unwrap();
        assert_eq!(p.markers, vec![("Drop".to_string(), 1, true)]);
        for (src, msg) in [
            ("marker(3)", "name as text"),
            ("since('a', 0)", "whole number"),
            ("marker('a', 'b')", "is a number"),
            ("marker()", "takes 1 to 3"),
            ("since('a', 1, 'exact')", "is \"case\""),
            ("since('a', 1, 2)", "is \"case\""),
        ] {
            let e = Program::compile(src).expect_err(src);
            assert!(e.message.contains(msg), "{src}: {}", e.message);
        }
    }

    #[test]
    fn wiggle_and_random_are_deterministic_and_bounded() {
        let a = at("wiggle(3, 5)", 1.234).unwrap();
        assert_eq!(Some(a), at("wiggle(3, 5)", 1.234));
        for k in 0..400 {
            let t = k as f64 * 0.0137;
            let w = at("wiggle(2, 5)", t).unwrap() - Keys.keyed(t);
            assert!(w.abs() <= 5.0 + 1e-9, "{w} at {t}");
        }
        let r = at("random(3)", 0.0).unwrap();
        assert!((0.0..1.0).contains(&r));
        assert_ne!(r, at("random(4)", 0.0).unwrap());
        assert!((10.0..20.0).contains(&at("random(3, 10, 20)", 0.0).unwrap()));
        assert!(at("noise(t)", 0.3).unwrap().abs() <= 1.0);
        assert!(at("noise(t, 2, 3)", 0.3).unwrap().abs() <= 1.0);
    }

    /// The cost of one evaluation: `cargo test --release -p splinx-doc expr::tests::speed -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn speed() {
        for src in ["value + 8 * sin(tau * t / 2)", "wiggle(3, 5, 3, 0.5)", "u = linear(t, 1, 2, 0, 1)\nlerp(0, prop(7, 'x'), ease(u, 0, 1, 0, 1))"] {
            let p = Program::compile(src).unwrap();
            let n = 1_000_000;
            let t0 = std::time::Instant::now();
            let mut acc = 0.0;
            for k in 0..n {
                let t = f64::from(k) * 1e-5;
                acc += p.eval(&Moment { t, value: 1.0, fps: 30.0, duration: 10.0 }, &Keys).unwrap_or(0.0);
            }
            let ns = t0.elapsed().as_nanos() as f64 / f64::from(n);
            let t1 = std::time::Instant::now();
            for _ in 0..10_000 {
                std::hint::black_box(Program::compile(std::hint::black_box(src)).unwrap());
            }
            let compile_us = t1.elapsed().as_secs_f64() * 1e6 / 1e4;
            println!("{ns:7.1} ns per evaluation, {compile_us:6.2} µs to compile: {src:?} ({acc:.1})");
        }
    }

    #[test]
    fn constants_fold_and_errors_point_at_the_text() {
        assert!(Program::compile("2 * sin(pi / 2) + 1").unwrap().is_constant());
        assert!(Program::compile("3 if 1 > 0 else 4").unwrap().is_constant());
        assert!(!Program::compile("random(1)").unwrap().is_constant());
        let deep = format!("{}1{}", "(".repeat(70), ")".repeat(70));
        for (src, msg) in [
            ("1 +", "ends too early"),
            ("foo + 1", "unknown name `foo`"),
            ("sin(1, 2)", "takes 1 argument"),
            ("linear(t, 1, 2, 3)", "takes 3 arguments"),
            ("loop('spin')", "loop mode"),
            ("loop(1)", "loop mode is text"),
            ("prop(t, 'x')", "whole number"),
            ("prop(3, 'fill')", "number property"),
            ("prop(3)", "needs a property name"),
            ("propAt(3, 'x')", "needs a time"),
            ("sin('x')", "not text"),
            ("t = 1\nt", "built-in"),
            ("1\n2", "last line"),
            ("u = 1", "no result"),
            ("'a'", "only allowed"),
            ("'a", "closing quote"),
            ("sin", "is a function"),
            ("3 $ 4", "isn't part"),
            ("1 if t", "expected `else`"),
            ("max(1, 2", "expected `)`"),
            (deep.as_str(), "nests"),
        ] {
            let e = Program::compile(src).expect_err(src);
            assert!(e.message.contains(msg), "{src}: {}", e.message);
        }
        let e = Program::compile("u = 1\nv = foo").unwrap_err();
        assert_eq!(e.line_col("u = 1\nv = foo"), (2, 5));
        assert!(Program::compile(&"1+".repeat(MAX_SOURCE)).is_err(), "too long");
    }
}
