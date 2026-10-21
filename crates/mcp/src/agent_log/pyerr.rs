//! Python tracebacks, read for the agent log: the exception, its message, the frame in the user's
//! script and in the `splinx` package, and the `splinx` name involved when one can be told
//! (`splinx.draw.line` missing, `eye.axes` used as a value though it is a method).

use serde_json::{Map, Value, json};

/// What went wrong in one Python traceback.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PyError {
    /// The exception class (`AttributeError`).
    pub kind: String,
    /// Its message, without Python's own `Did you mean: …?` suffix.
    pub message: String,
    /// What sort of mistake: `missing_attribute`, `method_not_called`, `not_callable`,
    /// `unexpected_kwarg`, `missing_argument`, `missing_module`, `name_error` or `exception`.
    pub category: &'static str,
    /// The API name involved, when it can be told (`splinx.draw.line`, `Eye.axes`, `eye.axes`).
    pub symbol: Option<String>,
    /// For a missing attribute of a module: the module (`splinx.draw`) and the name (`line`).
    pub missing: Option<(String, String)>,
    /// The innermost frame in the user's script: `script.py:44 in label: R_, U_, D_ = eye.axes`.
    pub frame: Option<String>,
    /// The innermost frame in the `splinx` package: `splinx/draw.py:1070 in __getattr__`.
    pub lib_frame: Option<String>,
    /// Python's own suggestion (`Did you mean: 'live'?`), if any.
    pub py_suggestion: Option<String>,
}

impl PyError {
    pub fn to_value(&self) -> Value {
        let mut o = Map::new();
        o.insert("type".into(), json!(self.kind));
        o.insert("message".into(), json!(cap(&self.message, 300)));
        o.insert("category".into(), json!(self.category));
        let opt = [
            ("symbol", self.symbol.as_deref()),
            ("frame", self.frame.as_deref()),
            ("lib_frame", self.lib_frame.as_deref()),
            ("py_suggestion", self.py_suggestion.as_deref()),
        ];
        for (k, v) in opt {
            if let Some(v) = v {
                o.insert(k.into(), json!(cap(v, 200)));
            }
        }
        Value::Object(o)
    }
}

/// `s` cut to `n` characters (with `…`).
pub fn cap(s: &str, n: usize) -> String {
    if s.chars().count() <= n { s.to_string() } else { s.chars().take(n).collect::<String>() + "…" }
}

struct Frame {
    file: String,
    line: String,
    func: String,
    source: Option<String>,
}

/// `  File "x.py", line 12, in f` → its parts.
fn parse_frame(line: &str) -> Option<Frame> {
    let rest = line.trim_start().strip_prefix("File \"")?;
    let (file, rest) = rest.split_once("\", line ")?;
    let (num, func) = rest.split_once(", in ").unwrap_or((rest, ""));
    Some(Frame { file: file.to_string(), line: num.trim().to_string(), func: func.trim().to_string(), source: None })
}

/// Whether `line` is the final `Type: message` (or bare `Type`) line of a traceback.
fn exception_line(line: &str) -> Option<(String, String)> {
    if line.starts_with(char::is_whitespace) {
        return None;
    }
    let (head, msg) = match line.split_once(": ") {
        Some((h, m)) => (h, m),
        None => (line.trim_end(), ""),
    };
    let valid = !head.is_empty()
        && head.chars().next().is_some_and(|c| c.is_ascii_uppercase() || c == '_')
        && head.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.');
    let looks =
        head.ends_with("Error") || head.ends_with("Exception") || head.ends_with("Exit") || head.ends_with("Interrupt") || head.ends_with("Warning");
    (valid && (looks || !msg.is_empty())).then(|| (head.rsplit('.').next().unwrap_or(head).to_string(), msg.trim().to_string()))
}

/// The user's script, not the package, the standard library or another installed module.
fn is_user_file(file: &str) -> bool {
    let f = file.replace('\\', "/");
    if f.starts_with('<') {
        return f == "<string>" || f == "<stdin>" || f.starts_with("<script");
    }
    !(f.contains("/splinx/") || f.contains("site-packages") || f.contains("/lib/python") || f.contains("/Lib/") || f.contains("/importlib/"))
}

/// The package-relative path of a file inside `splinx` (`splinx/draw.py`).
fn splinx_rel(file: &str) -> Option<String> {
    let f = file.replace('\\', "/");
    let i = f.rfind("/splinx/")?;
    f.get(i + 1..).map(str::to_string)
}

/// Read the last traceback in `text` (output lines may carry the `! ` stderr mark).
pub fn parse(text: &str) -> Option<PyError> {
    let lines: Vec<&str> = text.lines().map(|l| l.strip_prefix("! ").unwrap_or(l)).collect();
    // The header may follow other text on its line ("… couldn't print the help: Traceback …").
    let start = lines.iter().rposition(|l| l.contains("Traceback (most recent call last)"))?;
    let mut frames: Vec<Frame> = vec![];
    let mut exc: Option<(String, String)> = None;
    let mut i = start + 1;
    while let Some(l) = lines.get(i) {
        if let Some(f) = parse_frame(l) {
            frames.push(f);
        } else if l.starts_with("    ") && !l.trim().chars().all(|c| matches!(c, '~' | '^' | ' ')) {
            if let Some(f) = frames.last_mut()
                && f.source.is_none()
            {
                f.source = Some(l.trim().to_string());
            }
        } else if let Some(e) = exception_line(l) {
            exc = Some(e);
            // A message can go on over the following lines; the first one is enough here.
            break;
        }
        i += 1;
    }
    let (kind, raw) = exc?;
    let (message, py_suggestion) = match raw.rsplit_once(". Did you mean: ") {
        Some((m, s)) => (m.to_string(), Some(s.trim_end_matches('?').trim_matches('\'').to_string())),
        None => (raw.clone(), None),
    };
    let user = frames.iter().rev().find(|f| is_user_file(&f.file));
    let lib = frames.iter().rev().find(|f| splinx_rel(&f.file).is_some());
    let frame = user.map(|f| {
        let name = f.file.replace('\\', "/").rsplit('/').next().unwrap_or(&f.file).to_string();
        let mut s = format!("{name}:{} in {}", f.line, f.func);
        if let Some(src) = &f.source {
            s.push_str(": ");
            s.push_str(&cap(src, 120));
        }
        s
    });
    let lib_frame = lib.and_then(|f| Some(format!("{}:{} in {}", splinx_rel(&f.file)?, f.line, f.func)));
    // The script's line of code names the culprit only when the error was raised right there.
    let direct = frames.last().is_some_and(|f| is_user_file(&f.file));
    let source = if direct { user.and_then(|f| f.source.as_deref()).unwrap_or("") } else { "" };
    let (category, symbol, missing) = classify(&kind, &message, source);
    Some(PyError { kind, message, category, symbol, missing, frame, lib_frame, py_suggestion })
}

/// The quoted parts of a message: `module 'a' has no attribute 'b'` → [a, b].
fn quoted(msg: &str) -> Vec<String> {
    let mut out = vec![];
    let mut rest = msg;
    while let Some(i) = rest.find('\'') {
        let after = &rest[i + 1..];
        let Some(j) = after.find('\'') else { break };
        out.push(after[..j].to_string());
        rest = &after[j + 1..];
    }
    out
}

/// The attribute in a line of code that isn't called, when there is just one:
/// `R_, U_, D_ = eye.axes` → `eye.axes` (with several it can't be told which one failed).
fn uncalled_attribute(src: &str) -> Option<String> {
    only(attribute_refs(src).into_iter().filter(|(_, called)| !called))
}

/// The attribute in a line of code that is called, when there is just one: `p.frame()` → `p.frame`.
fn called_attribute(src: &str) -> Option<String> {
    only(attribute_refs(src).into_iter().filter(|(_, called)| *called))
}

fn only(mut refs: impl Iterator<Item = (String, bool)>) -> Option<String> {
    let first = refs.next()?;
    refs.next().is_none().then_some(first.0)
}

/// `obj.attr` references in a line of code, with whether each is called.
fn attribute_refs(src: &str) -> Vec<(String, bool)> {
    let ident = |c: char| c.is_alphanumeric() || c == '_';
    let mut out = vec![];
    for (i, _) in src.match_indices('.') {
        let obj: String = src[..i].chars().rev().take_while(|c| ident(*c)).collect::<Vec<_>>().into_iter().rev().collect();
        let attr: String = src[i + 1..].chars().take_while(|c| ident(*c)).collect();
        if obj.is_empty() || attr.is_empty() || obj.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let called = src[i + 1 + attr.len()..].trim_start().starts_with('(');
        out.push((format!("{obj}.{attr}"), called));
    }
    out
}

type Classified = (&'static str, Option<String>, Option<(String, String)>);

fn classify(kind: &str, msg: &str, src: &str) -> Classified {
    let q = quoted(msg);
    let first = |s: &str| s.split('(').next().unwrap_or(s).to_string();
    match kind {
        "AttributeError" => {
            if msg.starts_with("module ")
                && let [module, name, ..] = q.as_slice()
            {
                return ("missing_attribute", Some(format!("{module}.{name}")), Some((module.clone(), name.clone())));
            }
            if (msg.starts_with("type object ") || msg.contains("object has no attribute"))
                && let [ty, name, ..] = q.as_slice()
            {
                return ("missing_attribute", Some(format!("{ty}.{name}")), None);
            }
            ("missing_attribute", uncalled_attribute(src).or_else(|| called_attribute(src)), None)
        }
        "ImportError" if msg.starts_with("cannot import name") => match q.as_slice() {
            [name, module, ..] => ("missing_attribute", Some(format!("{module}.{name}")), Some((module.clone(), name.clone()))),
            _ => ("missing_attribute", None, None),
        },
        "ModuleNotFoundError" => ("missing_module", q.first().cloned(), None),
        "NameError" => ("name_error", q.first().cloned(), None),
        "TypeError" => {
            let method_value =
                ["non-iterable method", "'method' object", "and 'method'", "'method' and", "bound method"].iter().any(|n| msg.contains(n));
            if method_value {
                return ("method_not_called", uncalled_attribute(src), None);
            }
            if msg.contains("is not callable") || msg.contains("is not a callable object") {
                return ("not_callable", called_attribute(src), None);
            }
            if let Some(head) = msg.split(" got an unexpected keyword argument").next().filter(|_| msg.contains("unexpected keyword"))
                && let Some(arg) = q.last()
            {
                return ("unexpected_kwarg", Some(format!("{}({arg}=)", first(head).trim_end_matches(".__init__"))), None);
            }
            if msg.contains(" missing ") && msg.contains("required") {
                let head = msg.split(" missing ").next().unwrap_or("");
                return ("missing_argument", Some(first(head).trim_end_matches(".__init__").to_string()), None);
            }
            if msg.contains("positional argument") {
                let head = msg.split(" takes ").next().unwrap_or("");
                return ("wrong_arguments", Some(first(head).trim_end_matches(".__init__").to_string()), None);
            }
            ("exception", None, None)
        }
        _ => ("exception", None, None),
    }
}

/// A message with its particulars taken out, so the same mistake groups: numbers → `N`, long
/// quoted values and object reprs → `…`.
pub fn normalise(msg: &str) -> String {
    let mut out = String::with_capacity(msg.len());
    let mut chars = msg.chars().peekable();
    while let Some(c) = chars.next() {
        if c.is_ascii_digit() {
            while chars.peek().is_some_and(|d| d.is_ascii_digit() || *d == '.') {
                chars.next();
            }
            out.push('N');
        } else if c == '\'' {
            let mut inner = String::new();
            let mut closed = false;
            for d in chars.by_ref() {
                if d == '\'' {
                    closed = true;
                    break;
                }
                inner.push(d);
            }
            if inner.chars().count() > 40 || !closed {
                out.push_str("'…'");
            } else {
                out.push('\'');
                out.push_str(&inner);
                out.push('\'');
            }
        } else if c == '(' {
            // `Molecule('1HSG', 1686 atoms)` and the like: the contents vary, the type doesn't.
            let mut depth = 1;
            for d in chars.by_ref() {
                match d {
                    '(' => depth += 1,
                    ')' => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
            }
            out.push_str("(…)");
        } else {
            out.push(c);
        }
    }
    cap(out.trim(), 160)
}

/// Words agents reach for that Splinx spells differently (`sx.line` is `sx.poly`).
const SYNONYMS: &[(&str, &[&str])] = &[
    ("line", &["poly", "path", "arrow", "segment", "hline", "vline"]),
    ("polyline", &["poly", "path", "polygon"]),
    ("segment", &["poly", "path", "line"]),
    ("rectangle", &["rect", "box"]),
    ("square", &["rect", "box"]),
    ("box", &["rect", "rectangle"]),
    ("label", &["text", "tex", "label"]),
    ("text", &["tex", "text", "label"]),
    ("dot", &["circle", "point", "dot"]),
    ("point", &["dot", "circle"]),
    ("color", &["colour", "rgb", "palette"]),
    ("colour", &["color", "rgb", "palette"]),
    ("curve", &["path", "bezier", "spline", "poly"]),
    ("bezier", &["path", "curve", "spline"]),
    ("fill", &["paint", "fill"]),
    ("group", &["group", "layer"]),
];

/// Edit distance (Levenshtein), capped work for short names.
fn distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur = vec![0; b.len() + 1];
    for (i, ca) in a.iter().enumerate() {
        cur[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let sub = prev[j] + usize::from(ca != cb);
            cur[j + 1] = sub.min(prev[j + 1] + 1).min(cur[j] + 1);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()]
}

/// The names in `names` closest to `wanted`, best first (at most `n`): known synonyms, then names
/// that contain it or that it contains, then small spelling differences. Private names are left out.
pub fn close_names(wanted: &str, names: &[String], n: usize) -> Vec<String> {
    let w = wanted.to_lowercase();
    let mut scored: Vec<(u32, usize, &String)> = vec![];
    let syn: &[&str] = SYNONYMS.iter().find(|(k, _)| *k == w).map_or(&[], |(_, v)| *v);
    for name in names.iter().filter(|n| !n.starts_with('_')) {
        let l = name.to_lowercase();
        if l == w {
            continue;
        }
        let d = distance(&w, &l);
        let score = if let Some(rank) = syn.iter().position(|s| *s == l) {
            rank as u32
        } else if w.len() >= 3 && l.len() >= 3 && (l.contains(&w) || w.contains(&l)) {
            20
        } else if d * 3 <= w.len().max(l.len()) {
            40 + d as u32
        } else {
            continue;
        };
        scored.push((score, d, name));
    }
    scored.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.len().cmp(&b.2.len())).then(a.2.cmp(b.2)));
    scored.into_iter().take(n).map(|(_, _, s)| s.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const MISSING: &str = "! Traceback (most recent call last):\n!   File \"world_live.py\", line 74, in <module>\n!     sx.Anim(\"x\", W, H).preview()\n!     ~~~~~~~^^\n!   File \"/home/u/splinx/clients/python/splinx/anim/export.py\", line 228, in preview\n!     return self._record(s, n, doc)\n!   File \"world_live.py\", line 49, in label\n!     sx.line(x + 8, y - 8, x + 34, y - 30, stroke=LILAC)\n!     ^^^^^^^\n!   File \"/home/u/splinx/clients/python/splinx/draw.py\", line 1070, in __getattr__\n!     raise AttributeError(f\"module {__name__!r} has no attribute {name!r}\")\n! AttributeError: module 'splinx.draw' has no attribute 'line'. Did you mean: 'live'?";

    #[test]
    fn a_missing_module_attribute_names_the_symbol_and_the_frames() {
        let e = parse(MISSING).unwrap();
        assert_eq!(e.kind, "AttributeError");
        assert_eq!(e.message, "module 'splinx.draw' has no attribute 'line'");
        assert_eq!(e.category, "missing_attribute");
        assert_eq!(e.symbol.as_deref(), Some("splinx.draw.line"));
        assert_eq!(e.missing, Some(("splinx.draw".into(), "line".into())));
        assert_eq!(e.py_suggestion.as_deref(), Some("live"));
        assert_eq!(e.frame.as_deref(), Some("world_live.py:49 in label: sx.line(x + 8, y - 8, x + 34, y - 30, stroke=LILAC)"));
        assert_eq!(e.lib_frame.as_deref(), Some("splinx/draw.py:1070 in __getattr__"));
    }

    #[test]
    fn a_method_used_as_a_value_points_at_the_attribute() {
        let tb = "Traceback (most recent call last):\n  File \"world_live.py\", line 44, in label\n    R_, U_, D_ = eye.axes\n    ^^^^^^^^^^\nTypeError: cannot unpack non-iterable method object";
        let e = parse(tb).unwrap();
        assert_eq!((e.category, e.symbol.as_deref()), ("method_not_called", Some("eye.axes")));
        let tb = "Traceback (most recent call last):\n  File \"<string>\", line 5, in <module>\n    print(inspect.signature(p.atoms_molecule))\n  File \"/usr/lib/python3.14/inspect.py\", line 2436, in _signature_from_callable\n    raise TypeError('{!r} is not a callable object'.format(obj))\nTypeError: Molecule('1HSG', 1686 atoms, 1589 bonds) is not a callable object";
        let e = parse(tb).unwrap();
        assert_eq!(e.category, "not_callable");
        assert_eq!(e.symbol, None, "two calls on the line: can't tell which");
        assert_eq!(normalise(&e.message), "Molecule(…) is not a callable object");
        assert_eq!(e.frame.as_deref(), Some("<string>:5 in <module>: print(inspect.signature(p.atoms_molecule))"));
    }

    #[test]
    fn keyword_and_argument_mistakes_name_the_function() {
        let one = |m: &str| classify("TypeError", m, "");
        assert_eq!(one("circle() got an unexpected keyword argument 'r'").1.as_deref(), Some("circle(r=)"));
        assert_eq!(one("Anim.__init__() got an unexpected keyword argument 'size'").1.as_deref(), Some("Anim(size=)"));
        assert_eq!(one("arrow() missing 1 required positional argument: 'b'").1.as_deref(), Some("arrow"));
        assert_eq!(classify("AttributeError", "'Eye' object has no attribute 'look'", "").1.as_deref(), Some("Eye.look"));
        assert_eq!(classify("ImportError", "cannot import name 'line' from 'splinx.draw' (/x/draw.py)", "").1.as_deref(), Some("splinx.draw.line"));
        assert!(parse("no traceback here").is_none());
        let help = "python_help: python3 couldn't print the help: Traceback (most recent call last):\n  File \"<string>\", line 10, in <module>\n    o = getattr(o, part)\nAttributeError: module 'splinx.draw' has no attribute 'polyline'. Did you mean: 'polygon'?";
        assert_eq!(parse(help).unwrap().symbol.as_deref(), Some("splinx.draw.polyline"));
    }

    #[test]
    fn normalising_takes_out_the_particulars() {
        assert_eq!(normalise("index 12 is out of bounds for axis 0 with size 3"), "index N is out of bounds for axis N with size N");
        assert_eq!(normalise("module 'splinx.draw' has no attribute 'line'"), "module 'splinx.draw' has no attribute 'line'");
    }

    #[test]
    fn close_names_prefer_synonyms_then_containment_then_spelling() {
        let names: Vec<String> = ["poly", "polygon", "live", "arrow", "path", "_private", "circle", "rect"].iter().map(|s| s.to_string()).collect();
        assert_eq!(close_names("line", &names, 3), vec!["poly", "path", "arrow"]);
        assert_eq!(close_names("polyline", &names, 2), vec!["poly", "path"]);
        assert_eq!(close_names("circel", &names, 2), vec!["circle"]);
        assert!(close_names("zzzz", &names, 3).is_empty());
    }
}
