//! Colour expressions: a colour property (fill, stroke, a gradient stop, an effect's colour) computed at each moment.
//!
//! A colour track's expression ([`crate::animation::Track::expr`] on a colour [`crate::animation::Prop`]) is built
//! from colours and numbers:
//!
//! - a colour written `#rrggbb` (or `#rgb`, quoted or not), or `value`: the colour from the property's keys (or as
//!   drawn) at this moment;
//! - `mix(a, b, u)`: colour `a` to colour `b` a share `u` of the way (0 to 1, held outside), in OKLab, where equal
//!   steps look equal;
//! - `rgb(r, g, b)`: channels 0 to 255.
//!
//! Every number is an expression of [`crate::expr`], so a colour can follow a spoken word:
//! `mix("#3B5BDB", "#E8590C", ease(since("wrap"), 0, 0.4, 0, 1))` turns blue to orange over the 0.4 s after "wrap".

use splinx_color::Color;

use crate::expr::{ExprError, Host, Moment, Program};

/// The longest colour expression, in bytes.
const MAX_SOURCE: usize = 4000;
/// How deep colours may nest (`mix` inside `mix`).
const MAX_DEPTH: usize = 16;

/// A compiled colour expression.
#[derive(Debug)]
pub enum ColorExpr {
    Color(Color),
    /// The keyed colour now.
    Value,
    Mix(Box<ColorExpr>, Box<ColorExpr>, Box<Program>),
    Rgb(Box<[Program; 3]>),
}

/// `src[from..to]` with the spaces around it trimmed, and where it starts.
fn trimmed(src: &str, from: usize, to: usize) -> (&str, usize) {
    let s = &src[from..to];
    let lead = s.len() - s.trim_start().len();
    (s.trim(), from + lead)
}

/// The top-level arguments of a call whose parentheses are `open`..`close` in `src`: (start, end) of each.
fn args(src: &str, open: usize, close: usize) -> Vec<(usize, usize)> {
    let (mut out, mut depth, mut quote, mut start) = (vec![], 0i32, None::<char>, open + 1);
    for (i, c) in src[open + 1..close].char_indices() {
        let i = i + open + 1;
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, '(' | '[') => depth += 1,
            (None, ')' | ']') => depth -= 1,
            (None, ',') if depth == 0 => {
                out.push((start, i));
                start = i + 1;
            }
            _ => {}
        }
    }
    if !src[start..close].trim().is_empty() || !out.is_empty() {
        out.push((start, close));
    }
    out
}

/// The `)` closing the `(` at `open`, outside quotes.
fn closing(src: &str, open: usize) -> Option<usize> {
    let (mut depth, mut quote) = (0i32, None::<char>);
    for (i, c) in src[open..].char_indices() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, '(') => depth += 1,
            (None, ')') => {
                depth -= 1;
                if depth == 0 {
                    return Some(open + i);
                }
            }
            _ => {}
        }
    }
    None
}

/// A number argument at `at` in `src`: compiled, its errors placed in `src`.
fn number(src: &str, from: usize, to: usize) -> Result<Program, ExprError> {
    let (s, at) = trimmed(src, from, to);
    if s.is_empty() {
        return Err(ExprError::new("a number is missing", at));
    }
    Program::compile(s).map_err(|e| ExprError::new(e.message, at + e.at))
}

fn color(src: &str, from: usize, to: usize, depth: usize) -> Result<ColorExpr, ExprError> {
    let (s, at) = trimmed(src, from, to);
    if depth > MAX_DEPTH {
        return Err(ExprError::new(format!("colours nest at most {MAX_DEPTH} deep"), at));
    }
    if s.is_empty() {
        return Err(ExprError::new("a colour is missing: \"#rrggbb\", value, mix(a, b, u) or rgb(r, g, b)", at));
    }
    let unquoted =
        s.strip_prefix('"').and_then(|r| r.strip_suffix('"')).or_else(|| s.strip_prefix('\'').and_then(|r| r.strip_suffix('\''))).unwrap_or(s);
    if unquoted.starts_with('#') {
        return Color::from_hex(unquoted)
            .map(ColorExpr::Color)
            .ok_or_else(|| ExprError::new(format!("{unquoted} is not a colour: #rrggbb or #rgb"), at));
    }
    if s == "value" {
        return Ok(ColorExpr::Value);
    }
    let name_end =
        s.find('(').ok_or_else(|| ExprError::new(format!("`{s}` is not a colour: \"#rrggbb\", value, mix(a, b, u) or rgb(r, g, b)"), at))?;
    let name = s[..name_end].trim();
    let open = at + name_end;
    let close = closing(src, open).ok_or_else(|| ExprError::new("a `(` is not closed", open))?;
    if !src[close + 1..to].trim().is_empty() {
        return Err(ExprError::new("a colour expression is one colour: nothing may follow it", close + 1));
    }
    let a = args(src, open, close);
    let count = |n: usize| {
        if a.len() == n { Ok(()) } else { Err(ExprError::new(format!("`{name}` takes {n} arguments, not {}", a.len()), open)) }
    };
    match name {
        "mix" => {
            count(3)?;
            Ok(ColorExpr::Mix(
                Box::new(color(src, a[0].0, a[0].1, depth + 1)?),
                Box::new(color(src, a[1].0, a[1].1, depth + 1)?),
                Box::new(number(src, a[2].0, a[2].1)?),
            ))
        }
        "rgb" => {
            count(3)?;
            Ok(ColorExpr::Rgb(Box::new([number(src, a[0].0, a[0].1)?, number(src, a[1].0, a[1].1)?, number(src, a[2].0, a[2].1)?])))
        }
        _ => Err(ExprError::new(format!("unknown colour function `{name}`: mix(a, b, u) or rgb(r, g, b)"), at)),
    }
}

impl ColorExpr {
    /// `src` compiled, or where and why it doesn't compile.
    pub fn compile(src: &str) -> Result<ColorExpr, ExprError> {
        if src.len() > MAX_SOURCE {
            return Err(ExprError::new(format!("the expression is longer than {MAX_SOURCE} characters"), MAX_SOURCE));
        }
        color(src, 0, src.len(), 0)
    }

    /// The number expressions inside it (for the properties they read).
    pub fn programs(&self) -> Vec<&Program> {
        match self {
            ColorExpr::Color(_) | ColorExpr::Value => vec![],
            ColorExpr::Mix(a, b, u) => {
                let mut v = a.programs();
                v.extend(b.programs());
                v.push(u);
                v
            }
            ColorExpr::Rgb(c) => c.iter().collect(),
        }
    }

    /// The colour at moment `m`, `value` being the keyed colour then; `None` when a number can't be worked out.
    pub fn eval(&self, m: &Moment, host: &dyn Host, value: Color) -> Option<Color> {
        Some(match self {
            ColorExpr::Color(c) => *c,
            ColorExpr::Value => value,
            ColorExpr::Mix(a, b, u) => {
                let u = u.eval(m, host)?;
                if !u.is_finite() {
                    return None;
                }
                crate::animation::mix(&a.eval(m, host, value)?, &b.eval(m, host, value)?, u.clamp(0.0, 1.0))
            }
            ColorExpr::Rgb(c) => {
                let mut ch = [0f32; 3];
                for (k, p) in c.iter().enumerate() {
                    let v = p.eval(m, host)?;
                    if !v.is_finite() {
                        return None;
                    }
                    ch[k] = (v / 255.0).clamp(0.0, 1.0) as f32;
                }
                Color::rgb(ch[0], ch[1], ch[2])
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct At(f64);
    impl Host for At {
        fn read(&self, _: &crate::expr::Ref, _: f64) -> f64 {
            0.0
        }
        fn keyed(&self, _: f64) -> f64 {
            0.0
        }
        fn key_span(&self) -> Option<(f64, f64)> {
            None
        }
        fn seed(&self) -> u64 {
            1
        }
        fn marker(&self, name: &str, _: u32) -> Option<f64> {
            (name == "wrap").then_some(self.0)
        }
    }

    fn at(src: &str, t: f64) -> Color {
        let m = Moment { t, value: 0.0, fps: 30.0, duration: 10.0 };
        ColorExpr::compile(src).unwrap().eval(&m, &At(2.0), Color::rgb(0.0, 1.0, 0.0)).unwrap()
    }

    #[test]
    fn colours_mix_in_oklab_and_follow_markers() {
        let blue = Color::from_hex("#3B5BDB").unwrap();
        let orange = Color::from_hex("#E8590C").unwrap();
        let src = "mix(\"#3B5BDB\", '#E8590C', linear(since(\"wrap\"), 0, 0.5, 0, 1))";
        assert_eq!(at(src, 1.0).to_hex(), blue.to_hex(), "before the word");
        assert_eq!(at(src, 3.0).to_hex(), orange.to_hex(), "after it, held");
        assert_eq!(at(src, 2.25).to_hex(), crate::animation::mix(&blue, &orange, 0.5).to_hex(), "halfway, in OKLab");
        assert_eq!(at("value", 0.0).to_hex(), "#00ff00");
        assert_eq!(
            at("mix(value, #000, 0.5)", 0.0).to_hex(),
            crate::animation::mix(&Color::rgb(0.0, 1.0, 0.0), &Color::rgb(0.0, 0.0, 0.0), 0.5).to_hex()
        );
        assert_eq!(at("rgb(255, 128 + 0 * t, 0)", 0.0).to_hex(), Color::rgb8(255, 128, 0).to_hex());
        assert_eq!(at("mix(mix(#f00, #00f, 0), #0f0, 1)", 0.0).to_hex(), "#00ff00", "nested");
    }

    #[test]
    fn errors_point_into_the_source() {
        let e = ColorExpr::compile("mix(#f00, #00f)").unwrap_err();
        assert!(e.message.contains("3 arguments"), "{}", e.message);
        let e = ColorExpr::compile("mix(#f00, #00f, foo(1))").unwrap_err();
        assert_eq!(e.at, 16, "{}", e.message);
        assert!(ColorExpr::compile("#zzz").is_err());
        assert!(ColorExpr::compile("blend(#f00, #00f, 1)").unwrap_err().message.contains("unknown colour function"));
        assert!(ColorExpr::compile("mix(#f00, #00f, 1) + 1").is_err());
        assert!(ColorExpr::compile("t * 2").is_err());
    }
}
