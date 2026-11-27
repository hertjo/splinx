//! f(z) typed as text: the motion engine's expression surface (`splinx_doc::expr`) on complex numbers.
//!
//! ```text
//! (z^2 - 1) / (z^2 + 1)
//! exp(z) + a                      # a: a named parameter (complex; the effect numbers /a and /aIm)
//! w = z - 1; w^3 - 2w             # local names on earlier lines (or after ;), the last line is the value
//! mobius(z, a, b, c, d)           # (a z + b) / (c z + d)
//! zeta(z), gamma(z)
//! ```
//!
//! - numbers (`2`, `0.5`, `1e-3`), `+ - * /`, powers `**` or `^` (right to left, above unary minus: `-z^2` is
//!   `-(z^2)`), brackets; a number written against a name or bracket multiplies it (`2z`, `0.5i`, `3(z - 1)`);
//! - names: `z`, `i`, `pi`, `e`, `tau`, locals, and any other name is a parameter;
//! - functions: see [`FUNCTIONS`]. `log` and `ln` are both the principal natural logarithm (as numpy).
//!
//! Text compiles once to a [`Program`]: a flat list of operations, each reading earlier ones, constants folded and
//! whole powers turned into products. Evaluating it allocates nothing beyond a scratch list the caller keeps, and is
//! a pure function of z and the parameters. The same list is what the GPU kernel's code is written from.

use std::fmt;

use crate::complex::{C, c, mobius};

/// The longest expression accepted, in bytes.
pub const MAX_SOURCE: usize = 4096;
/// The most operations one program may hold after folding.
pub const MAX_OPS: usize = 512;
/// The most named parameters.
pub const MAX_PARAMS: usize = 16;
/// How deeply brackets and operators may nest.
const MAX_NESTING: usize = 64;

/// What went wrong compiling an expression: a message and where (a byte offset into the text).
#[derive(Clone, Debug, PartialEq)]
pub struct ExprError {
    pub message: String,
    pub at: usize,
}

impl ExprError {
    fn new(message: impl Into<String>, at: usize) -> Self {
        Self { message: message.into(), at }
    }
}

impl fmt::Display for ExprError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (at character {})", self.message, self.at + 1)
    }
}

/// A function of one complex argument.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum F1 {
    Exp,
    Ln,
    Sqrt,
    Sin,
    Cos,
    Tan,
    Sinh,
    Cosh,
    Tanh,
    Asin,
    Acos,
    Atan,
    Gamma,
    Zeta,
    Conj,
    Re,
    Im,
    Abs,
    Arg,
}

impl F1 {
    /// Its value at `z`.
    pub fn apply(self, z: C) -> C {
        match self {
            F1::Exp => z.exp(),
            F1::Ln => z.ln(),
            F1::Sqrt => z.sqrt(),
            F1::Sin => z.sin(),
            F1::Cos => z.cos(),
            F1::Tan => z.tan(),
            F1::Sinh => z.sinh(),
            F1::Cosh => z.cosh(),
            F1::Tanh => z.tanh(),
            F1::Asin => z.asin(),
            F1::Acos => z.acos(),
            F1::Atan => z.atan(),
            F1::Gamma => z.gamma(),
            F1::Zeta => z.zeta(),
            F1::Conj => z.conj(),
            F1::Re => C::real(z.re),
            F1::Im => C::real(z.im),
            F1::Abs => C::real(z.abs()),
            F1::Arg => C::real(z.arg()),
        }
    }

    /// Its name in expressions.
    pub fn name(self) -> &'static str {
        match self {
            F1::Exp => "exp",
            F1::Ln => "log",
            F1::Sqrt => "sqrt",
            F1::Sin => "sin",
            F1::Cos => "cos",
            F1::Tan => "tan",
            F1::Sinh => "sinh",
            F1::Cosh => "cosh",
            F1::Tanh => "tanh",
            F1::Asin => "asin",
            F1::Acos => "acos",
            F1::Atan => "atan",
            F1::Gamma => "gamma",
            F1::Zeta => "zeta",
            F1::Conj => "conj",
            F1::Re => "re",
            F1::Im => "im",
            F1::Abs => "abs",
            F1::Arg => "arg",
        }
    }
}

/// The functions an expression may call: (name, arguments, what it is).
pub const FUNCTIONS: &[(&str, usize, &str)] = &[
    ("exp", 1, "e to the power z"),
    ("log", 1, "principal natural logarithm (cut on the negative reals); ln is the same"),
    ("ln", 1, "principal natural logarithm"),
    ("sqrt", 1, "principal square root (cut on the negative reals)"),
    ("pow", 2, "pow(a, b): a to the power b, principal branch (whole real b: a product)"),
    ("sin", 1, "sine"),
    ("cos", 1, "cosine"),
    ("tan", 1, "tangent"),
    ("sinh", 1, "hyperbolic sine"),
    ("cosh", 1, "hyperbolic cosine"),
    ("tanh", 1, "hyperbolic tangent"),
    ("asin", 1, "principal arcsine (cuts on the reals beyond ±1)"),
    ("acos", 1, "principal arccosine (cuts on the reals beyond ±1)"),
    ("atan", 1, "principal arctangent (cuts on the imaginary axis beyond ±i)"),
    ("gamma", 1, "the Gamma function Γ(z) (poles at 0, −1, −2, …)"),
    ("zeta", 1, "the Riemann zeta function ζ(z) (pole at 1)"),
    ("mobius", 5, "mobius(z, a, b, c, d): the Möbius map (a z + b)/(c z + d)"),
    ("conj", 1, "complex conjugate"),
    ("re", 1, "real part"),
    ("im", 1, "imaginary part"),
    ("abs", 1, "modulus |z|"),
    ("arg", 1, "argument, −π to π"),
];

fn f1_named(name: &str) -> Option<F1> {
    Some(match name {
        "exp" => F1::Exp,
        "log" | "ln" => F1::Ln,
        "sqrt" => F1::Sqrt,
        "sin" => F1::Sin,
        "cos" => F1::Cos,
        "tan" => F1::Tan,
        "sinh" => F1::Sinh,
        "cosh" => F1::Cosh,
        "tanh" => F1::Tanh,
        "asin" => F1::Asin,
        "acos" => F1::Acos,
        "atan" => F1::Atan,
        "gamma" => F1::Gamma,
        "zeta" => F1::Zeta,
        "conj" => F1::Conj,
        "re" => F1::Re,
        "im" => F1::Im,
        "abs" => F1::Abs,
        "arg" => F1::Arg,
        _ => return None,
    })
}

/// One operation of a [`Program`]; arguments are indices of earlier operations.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op {
    /// The variable z.
    Z,
    Const(C),
    /// Named parameter `k` (see [`Program::params`]).
    Param(u16),
    Neg(u32),
    Add(u32, u32),
    Sub(u32, u32),
    Mul(u32, u32),
    Div(u32, u32),
    /// A power on the principal branch.
    Pow(u32, u32),
    /// A whole power, as a product.
    PowI(u32, i32),
    F1(F1, u32),
    /// (a z + b)/(c z + d): z, a, b, c, d.
    Mobius([u32; 5]),
}

/// A compiled expression.
#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    ops: Vec<Op>,
    result: u32,
    params: Vec<String>,
}

impl Program {
    /// Compile `src`.
    pub fn compile(src: &str) -> Result<Program, ExprError> {
        if src.len() > MAX_SOURCE {
            return Err(ExprError::new(format!("longer than {MAX_SOURCE} characters"), MAX_SOURCE));
        }
        let toks = lex(src)?;
        let mut p = Parser { toks, pos: 0, b: Builder::default(), locals: vec![], depth: 0 };
        let result = p.statements()?;
        Ok(Program { ops: p.b.ops, result, params: p.b.params })
    }

    /// The operations, in order.
    pub fn ops(&self) -> &[Op] {
        &self.ops
    }

    /// The operation whose value is the result.
    pub fn result(&self) -> u32 {
        self.result
    }

    /// The named parameters, in order of first use.
    pub fn params(&self) -> &[String] {
        &self.params
    }

    /// Does the value depend on z?
    pub fn uses_z(&self) -> bool {
        self.ops.iter().any(|o| matches!(o, Op::Z))
    }

    /// The parameters' values from numbers by name: `a` is `get("a") + i get("aIm")` (missing parts 0).
    pub fn param_values(&self, get: impl Fn(&str) -> Option<f64>) -> Vec<C> {
        self.params.iter().map(|n| c(get(n).unwrap_or(0.0), get(&format!("{n}Im")).unwrap_or(0.0))).collect()
    }

    /// f(z) with these parameter values (missing ones 0), using `scratch` for the intermediate values.
    pub fn eval_with(&self, z: C, params: &[C], scratch: &mut Vec<C>) -> C {
        scratch.clear();
        let at = |s: &Vec<C>, i: u32| s.get(i as usize).copied().unwrap_or_default();
        for op in &self.ops {
            let v = match *op {
                Op::Z => z,
                Op::Const(k) => k,
                Op::Param(k) => params.get(usize::from(k)).copied().unwrap_or_default(),
                Op::Neg(a) => -at(scratch, a),
                Op::Add(a, b) => at(scratch, a) + at(scratch, b),
                Op::Sub(a, b) => at(scratch, a) - at(scratch, b),
                Op::Mul(a, b) => at(scratch, a) * at(scratch, b),
                Op::Div(a, b) => at(scratch, a) / at(scratch, b),
                Op::Pow(a, b) => at(scratch, a).pow(at(scratch, b)),
                Op::PowI(a, n) => at(scratch, a).powi(n),
                Op::F1(f, a) => f.apply(at(scratch, a)),
                Op::Mobius([q, a, b, cc, d]) => mobius(at(scratch, q), at(scratch, a), at(scratch, b), at(scratch, cc), at(scratch, d)),
            };
            scratch.push(v);
        }
        at(scratch, self.result)
    }

    /// f(z) (allocates a scratch list; for many points keep one and use [`Program::eval_with`]).
    pub fn eval(&self, z: C, params: &[C]) -> C {
        self.eval_with(z, params, &mut Vec::with_capacity(self.ops.len()))
    }
}

// ------------------------------------------------------------------ lexing

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Num(f64),
    Name(String),
    Plus,
    Minus,
    Star,
    Slash,
    Pow,
    LParen,
    RParen,
    Comma,
    Assign,
    /// A line break or `;` (outside brackets).
    Sep,
}

fn lex(src: &str) -> Result<Vec<(Tok, usize)>, ExprError> {
    let b = src.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    let mut depth = 0usize;
    while i < b.len() {
        let ch = b[i];
        let start = i;
        match ch {
            b' ' | b'\t' | b'\r' => i += 1,
            b'#' => {
                while i < b.len() && b[i] != b'\n' {
                    i += 1;
                }
            }
            b'\n' | b';' => {
                if depth == 0 {
                    out.push((Tok::Sep, start));
                }
                i += 1;
            }
            b'0'..=b'9' | b'.' => {
                while i < b.len() && (b[i].is_ascii_digit() || b[i] == b'.') {
                    i += 1;
                }
                // an exponent: e or E, a sign, digits (else the e is a name multiplied: 2e is 2·e)
                if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
                    let mut j = i + 1;
                    if j < b.len() && (b[j] == b'+' || b[j] == b'-') {
                        j += 1;
                    }
                    if j < b.len() && b[j].is_ascii_digit() {
                        while j < b.len() && b[j].is_ascii_digit() {
                            j += 1;
                        }
                        i = j;
                    }
                }
                let text = src.get(start..i).unwrap_or("");
                let v: f64 = text.parse().map_err(|_| ExprError::new(format!("not a number: {text}"), start))?;
                out.push((Tok::Num(v), start));
            }
            b'a'..=b'z' | b'A'..=b'Z' | b'_' => {
                while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                    i += 1;
                }
                out.push((Tok::Name(src.get(start..i).unwrap_or("").to_string()), start));
            }
            b'+' => {
                out.push((Tok::Plus, start));
                i += 1;
            }
            b'-' => {
                out.push((Tok::Minus, start));
                i += 1;
            }
            b'*' => {
                if b.get(i + 1) == Some(&b'*') {
                    out.push((Tok::Pow, start));
                    i += 2;
                } else {
                    out.push((Tok::Star, start));
                    i += 1;
                }
            }
            b'^' => {
                out.push((Tok::Pow, start));
                i += 1;
            }
            b'/' => {
                out.push((Tok::Slash, start));
                i += 1;
            }
            b'(' => {
                depth += 1;
                out.push((Tok::LParen, start));
                i += 1;
            }
            b')' => {
                depth = depth.saturating_sub(1);
                out.push((Tok::RParen, start));
                i += 1;
            }
            b',' => {
                out.push((Tok::Comma, start));
                i += 1;
            }
            b'=' => {
                out.push((Tok::Assign, start));
                i += 1;
            }
            _ => {
                let shown = src.get(start..).and_then(|s| s.chars().next()).unwrap_or('?');
                return Err(ExprError::new(format!("unexpected character {shown:?}"), start));
            }
        }
    }
    Ok(out)
}

// ------------------------------------------------------------------ building, with folding

#[derive(Default)]
struct Builder {
    ops: Vec<Op>,
    params: Vec<String>,
}

impl Builder {
    fn konst(&self, i: u32) -> Option<C> {
        match self.ops.get(i as usize) {
            Some(Op::Const(k)) => Some(*k),
            _ => None,
        }
    }

    fn push(&mut self, op: Op, at: usize) -> Result<u32, ExprError> {
        // every argument a constant: the value now
        let args: Vec<u32> = match op {
            Op::Neg(a) | Op::PowI(a, _) | Op::F1(_, a) => vec![a],
            Op::Add(a, b) | Op::Sub(a, b) | Op::Mul(a, b) | Op::Div(a, b) | Op::Pow(a, b) => vec![a, b],
            Op::Mobius(v) => v.to_vec(),
            Op::Z | Op::Const(_) | Op::Param(_) => vec![],
        };
        let op = if !args.is_empty() && args.iter().all(|&a| self.konst(a).is_some()) {
            let mut scratch = vec![];
            let tmp = Program { ops: self.ops.clone(), result: 0, params: vec![] };
            let mut t = tmp;
            t.ops.push(op);
            t.result = (t.ops.len() - 1) as u32;
            Op::Const(t.eval_with(C::ZERO, &[], &mut scratch))
        } else if let Op::Pow(a, b) = op
            && let Some(k) = self.konst(b)
            && k.im == 0.0
            && k.re.fract() == 0.0
            && k.re.abs() <= 64.0
        {
            Op::PowI(a, k.re as i32)
        } else {
            op
        };
        if self.ops.len() >= MAX_OPS {
            return Err(ExprError::new(format!("more than {MAX_OPS} operations"), at));
        }
        self.ops.push(op);
        Ok((self.ops.len() - 1) as u32)
    }

    fn param(&mut self, name: &str, at: usize) -> Result<u32, ExprError> {
        let k = match self.params.iter().position(|p| p == name) {
            Some(k) => k,
            None => {
                if self.params.len() >= MAX_PARAMS {
                    return Err(ExprError::new(format!("more than {MAX_PARAMS} parameters"), at));
                }
                self.params.push(name.to_string());
                self.params.len() - 1
            }
        };
        self.push(Op::Param(k as u16), at)
    }
}

// ------------------------------------------------------------------ parsing

struct Parser {
    toks: Vec<(Tok, usize)>,
    pos: usize,
    b: Builder,
    locals: Vec<(String, u32)>,
    depth: usize,
}

const RESERVED: [&str; 5] = ["z", "i", "pi", "e", "tau"];

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos).map(|t| &t.0)
    }

    fn at(&self) -> usize {
        self.toks.get(self.pos).map_or_else(|| self.toks.last().map_or(0, |t| t.1 + 1), |t| t.1)
    }

    fn eat(&mut self, t: &Tok) -> bool {
        if self.peek() == Some(t) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn statements(&mut self) -> Result<u32, ExprError> {
        let mut last = None;
        loop {
            while self.eat(&Tok::Sep) {}
            if self.peek().is_none() {
                break;
            }
            // name = …
            if let (Some((Tok::Name(n), at)), Some((Tok::Assign, _))) = (self.toks.get(self.pos).cloned(), self.toks.get(self.pos + 1)) {
                if RESERVED.contains(&n.as_str()) || f1_named(&n).is_some() || n == "pow" || n == "mobius" {
                    return Err(ExprError::new(format!("{n} is a built-in name"), at));
                }
                self.pos += 2;
                let v = self.expr()?;
                self.locals.retain(|(m, _)| *m != n);
                self.locals.push((n, v));
                last = None;
            } else {
                last = Some(self.expr()?);
            }
            match self.peek() {
                None | Some(Tok::Sep) => {}
                Some(_) => return Err(ExprError::new("expected an operator", self.at())),
            }
        }
        last.ok_or_else(|| ExprError::new("the last line must be the value (an expression)", self.at()))
    }

    fn expr(&mut self) -> Result<u32, ExprError> {
        self.depth += 1;
        if self.depth > MAX_NESTING {
            return Err(ExprError::new("nested too deeply", self.at()));
        }
        let mut a = self.term()?;
        loop {
            let at = self.at();
            if self.eat(&Tok::Plus) {
                let b = self.term()?;
                a = self.b.push(Op::Add(a, b), at)?;
            } else if self.eat(&Tok::Minus) {
                let b = self.term()?;
                a = self.b.push(Op::Sub(a, b), at)?;
            } else {
                break;
            }
        }
        self.depth -= 1;
        Ok(a)
    }

    fn term(&mut self) -> Result<u32, ExprError> {
        let mut a = self.unary()?;
        loop {
            let at = self.at();
            if self.eat(&Tok::Star) {
                let b = self.unary()?;
                a = self.b.push(Op::Mul(a, b), at)?;
            } else if self.eat(&Tok::Slash) {
                let b = self.unary()?;
                a = self.b.push(Op::Div(a, b), at)?;
            } else {
                break;
            }
        }
        Ok(a)
    }

    fn unary(&mut self) -> Result<u32, ExprError> {
        let at = self.at();
        self.depth += 1;
        if self.depth > MAX_NESTING {
            return Err(ExprError::new("nested too deeply", at));
        }
        let r = if self.eat(&Tok::Minus) {
            let a = self.unary()?;
            self.b.push(Op::Neg(a), at)
        } else if self.eat(&Tok::Plus) {
            self.unary()
        } else {
            self.power()
        };
        self.depth -= 1;
        r
    }

    fn power(&mut self) -> Result<u32, ExprError> {
        let a = self.implicit()?;
        let at = self.at();
        if self.eat(&Tok::Pow) {
            let b = self.unary()?;
            return self.b.push(Op::Pow(a, b), at);
        }
        Ok(a)
    }

    /// An atom, multiplied by a name or bracket written right after it when it is a number (`2z`, `3(z-1)`).
    fn implicit(&mut self) -> Result<u32, ExprError> {
        let number = matches!(self.peek(), Some(Tok::Num(_)));
        let a = self.atom()?;
        if number && matches!(self.peek(), Some(Tok::Name(_) | Tok::LParen)) {
            let at = self.at();
            // the factor binds a power written on it: 2z^2 is 2·z²
            let b = self.power()?;
            return self.b.push(Op::Mul(a, b), at);
        }
        Ok(a)
    }

    fn atom(&mut self) -> Result<u32, ExprError> {
        let at = self.at();
        let Some((tok, _)) = self.toks.get(self.pos).cloned() else {
            return Err(ExprError::new("expected a value", at));
        };
        self.pos += 1;
        match tok {
            Tok::Num(v) => self.b.push(Op::Const(C::real(v)), at),
            Tok::LParen => {
                let v = self.expr()?;
                if !self.eat(&Tok::RParen) {
                    return Err(ExprError::new("expected )", self.at()));
                }
                Ok(v)
            }
            Tok::Name(n) => {
                if self.peek() == Some(&Tok::LParen) {
                    self.pos += 1;
                    let mut args = vec![];
                    if !self.eat(&Tok::RParen) {
                        loop {
                            args.push(self.expr()?);
                            if self.eat(&Tok::RParen) {
                                break;
                            }
                            if !self.eat(&Tok::Comma) {
                                return Err(ExprError::new("expected , or )", self.at()));
                            }
                        }
                    }
                    return self.call(&n, &args, at);
                }
                if let Some((_, v)) = self.locals.iter().rev().find(|(m, _)| *m == n) {
                    return Ok(*v);
                }
                match n.as_str() {
                    "z" => self.b.push(Op::Z, at),
                    "i" => self.b.push(Op::Const(C::I), at),
                    "pi" => self.b.push(Op::Const(C::real(std::f64::consts::PI)), at),
                    "tau" => self.b.push(Op::Const(C::real(std::f64::consts::TAU)), at),
                    "e" => self.b.push(Op::Const(C::real(std::f64::consts::E)), at),
                    _ if f1_named(&n).is_some() || n == "pow" || n == "mobius" => Err(ExprError::new(format!("{n} is a function: {n}(…)"), at)),
                    _ => self.b.param(&n, at),
                }
            }
            _ => Err(ExprError::new("expected a value", at)),
        }
    }

    fn call(&mut self, name: &str, args: &[u32], at: usize) -> Result<u32, ExprError> {
        let want = FUNCTIONS.iter().find(|f| f.0 == name).map(|f| f.1);
        let Some(want) = want else {
            let names: Vec<&str> = FUNCTIONS.iter().map(|f| f.0).collect();
            return Err(ExprError::new(format!("no function {name} (functions: {})", names.join(", ")), at));
        };
        if args.len() != want {
            return Err(ExprError::new(format!("{name} takes {want} argument{}", if want == 1 { "" } else { "s" }), at));
        }
        match (name, args) {
            ("pow", [a, b]) => self.b.push(Op::Pow(*a, *b), at),
            ("mobius", [q, a, b, cc, d]) => self.b.push(Op::Mobius([*q, *a, *b, *cc, *d]), at),
            (_, [a]) => match f1_named(name) {
                Some(f) => self.b.push(Op::F1(f, *a), at),
                None => Err(ExprError::new(format!("no function {name}"), at)),
            },
            _ => Err(ExprError::new(format!("{name}: wrong arguments"), at)),
        }
    }
}
