//! Text expressions: a text property computed from numbers, for counters, clocks and live labels.
//!
//! A text track's expression ([`crate::animation::Track::expr`] on [`crate::animation::Prop::Text`]) is a
//! *template*: plain text with fields in braces, each an expression of [`crate::expr`] and an optional format after
//! a colon: `{linear(t, 0, 2, 0, 1250):,.0f} users` shows "1,250 users" at 2 s. A format is an optional `,`
//! (thousands separated by commas) and an optional `.N` (N decimals, default 0), optionally followed by `f`;
//! without one a number shows as it is, up to six decimals. `{{` and `}}` write braces. Inside a field `value` is the
//! number the keyed text starts with (0 when it doesn't start with one), so `{value * 2:.1f}` doubles a keyed number.

use crate::expr::Program;

/// The longest template, in bytes.
const MAX_TEMPLATE: usize = 4000;
/// The most decimals a field shows.
const MAX_DECIMALS: usize = 12;

/// How a field's number is written.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Format {
    /// Digits after the point; `None`: as the number is (up to six, trailing zeros dropped).
    pub decimals: Option<usize>,
    /// Thousands separated by commas.
    pub thousands: bool,
}

#[derive(Debug)]
enum Part {
    Text(String),
    Field(Box<Program>, Format),
}

/// A compiled text template.
#[derive(Debug)]
pub struct Template {
    parts: Vec<Part>,
}

/// The format a spec after a field's colon names (`,`, `.2`, `,.0f`, `f`), or `None` when it isn't one.
fn format_of(spec: &str) -> Option<Format> {
    let s = spec.trim();
    let (thousands, s) = match s.strip_prefix(',') {
        Some(r) => (true, r),
        None => (false, s),
    };
    let s = s.strip_suffix('f').unwrap_or(s);
    if s.is_empty() {
        return Some(Format { decimals: thousands.then_some(0), thousands });
    }
    let d: usize = s.strip_prefix('.')?.parse().ok()?;
    Some(Format { decimals: Some(d.min(MAX_DECIMALS)), thousands })
}

/// `v` written as `f` says.
pub fn format_number(v: f64, f: Format) -> String {
    if !v.is_finite() {
        return String::new();
    }
    let raw = match f.decimals {
        Some(d) => format!("{v:.d$}"),
        None => {
            let s = format!("{v:.6}");
            let s = s.trim_end_matches('0').trim_end_matches('.').to_string();
            if s == "-0" { "0".into() } else { s }
        }
    };
    if !f.thousands {
        return raw;
    }
    let (sign, digits) = raw.strip_prefix('-').map_or(("", raw.as_str()), |r| ("-", r));
    let (int, frac) = digits.split_once('.').map_or((digits, None), |(i, fr)| (i, Some(fr)));
    let mut grouped = String::with_capacity(int.len() + int.len() / 3);
    for (k, c) in int.chars().enumerate() {
        if k > 0 && (int.len() - k) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(c);
    }
    match frac {
        Some(fr) => format!("{sign}{grouped}.{fr}"),
        None => format!("{sign}{grouped}"),
    }
}

impl Template {
    /// Compile `src`; an error names what is wrong and where.
    pub fn compile(src: &str) -> Result<Template, String> {
        if src.len() > MAX_TEMPLATE {
            return Err(format!("the text expression is longer than {MAX_TEMPLATE} characters"));
        }
        let mut parts = vec![];
        let mut text = String::new();
        let mut chars = src.char_indices().peekable();
        while let Some((i, c)) = chars.next() {
            match c {
                '{' if chars.peek().map(|p| p.1) == Some('{') => {
                    chars.next();
                    text.push('{');
                }
                '}' if chars.peek().map(|p| p.1) == Some('}') => {
                    chars.next();
                    text.push('}');
                }
                '}' => return Err(format!("a closing brace without an opening one at {i} (write }}}} for a brace)")),
                '{' => {
                    let rest = &src[i + 1..];
                    let end = rest.find('}').ok_or_else(|| format!("the field at {i} has no closing brace"))?;
                    let field = &rest[..end];
                    // a format after the last colon, when it is one
                    let (expr, fmt) = match field.rsplit_once(':') {
                        Some((e, spec)) => match format_of(spec) {
                            Some(f) => (e, f),
                            None => return Err(format!("`{spec}` is not a format: use , and .N, as in {{x:,.0f}}")),
                        },
                        None => (field, Format::default()),
                    };
                    if expr.trim().is_empty() {
                        return Err(format!("the field at {i} is empty"));
                    }
                    let program = Program::compile(expr).map_err(|e| format!("in {{{expr}}}: {e}"))?;
                    if !text.is_empty() {
                        parts.push(Part::Text(std::mem::take(&mut text)));
                    }
                    parts.push(Part::Field(Box::new(program), fmt));
                    // skip the field and its closing brace
                    for _ in 0..field.chars().count() + 1 {
                        chars.next();
                    }
                }
                c => text.push(c),
            }
        }
        if !text.is_empty() {
            parts.push(Part::Text(text));
        }
        Ok(Template { parts })
    }

    /// Whether it has any field (else it is plain text).
    pub fn has_fields(&self) -> bool {
        self.parts.iter().any(|p| matches!(p, Part::Field(..)))
    }

    /// The fields' programs (to check what they read).
    pub fn programs(&self) -> impl Iterator<Item = &Program> {
        self.parts.iter().filter_map(|p| match p {
            Part::Field(prog, _) => Some(&**prog),
            Part::Text(_) => None,
        })
    }

    /// The text, each field's number from `eval` (a field that gives none is left empty).
    pub fn render(&self, eval: &mut dyn FnMut(&Program) -> Option<f64>) -> String {
        let mut out = String::new();
        for p in &self.parts {
            match p {
                Part::Text(s) => out.push_str(s),
                Part::Field(prog, f) => {
                    if let Some(v) = eval(prog) {
                        out.push_str(&format_number(v, *f));
                    }
                }
            }
        }
        out
    }
}

/// The number a text starts with (after spaces; a sign, digits with commas, a decimal part), or 0.
pub fn leading_number(s: &str) -> f64 {
    let s = s.trim_start();
    let mut end = 0;
    for (i, c) in s.char_indices() {
        let ok = c.is_ascii_digit() || c == '.' || c == ',' || (i == 0 && (c == '-' || c == '+'));
        if !ok {
            break;
        }
        end = i + c.len_utf8();
    }
    s[..end].replace(',', "").parse().unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(src: &str, x: f64) -> String {
        let t = Template::compile(src).unwrap();
        let m = crate::expr::Moment { t: x, value: 0.0, fps: 30.0, duration: 5.0 };
        struct NoHost;
        impl crate::expr::Host for NoHost {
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
                0
            }
        }
        t.render(&mut |p| p.eval(&m, &NoHost))
    }

    #[test]
    fn fields_are_computed_and_formatted() {
        assert_eq!(render("{linear(t, 0, 2, 0, 1250):,.0f} users", 2.0), "1,250 users");
        assert_eq!(render("{t * 10:.1f} %", 1.234), "12.3 %");
        assert_eq!(render("t = {t}", 0.25), "t = 0.25");
        assert_eq!(render("{{braces}} {t:,}", 1234567.0), "{braces} 1,234,567");
        assert_eq!(render("{-t:,.2f}", 1234.5), "-1,234.50");
    }

    #[test]
    fn bad_templates_say_why() {
        assert!(Template::compile("{t").unwrap_err().contains("closing brace"));
        assert!(Template::compile("a } b").is_err());
        assert!(Template::compile("{t:%%}").unwrap_err().contains("not a format"));
        assert!(Template::compile("{sin(}").unwrap_err().starts_with("in {sin(}"));
        assert!(!Template::compile("plain").unwrap().has_fields());
    }

    #[test]
    fn the_leading_number_is_read() {
        assert_eq!(leading_number(" 1,250 users"), 1250.0);
        assert_eq!(leading_number("-3.5%"), -3.5);
        assert_eq!(leading_number("users"), 0.0);
    }
}
