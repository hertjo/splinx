//! `propose_palette`: a deck palette from an organisation's brand colours, to show the user before
//! building slides or figures with it. The tool only computes: it runs the `splinx` package's
//! `python -m splinx deck palette` with the Python the app runs scripts with, and returns the
//! palette's JSON, its Markdown table (role, hex, RGB) and the swatch card as an image (so the
//! agent sees it). The Agent panel shows the card with the table under it in the chat.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use serde_json::{Map, Value, json};

use crate::backend::Backend;
use crate::tools::ToolResult;

type Args = Map<String, Value>;

/// The tool's name.
pub const NAME: &str = "propose_palette";
/// Brand colours accepted, at most (the palette uses the first four).
const MAX_COLORS: usize = 8;
/// Sources cited, at most.
const MAX_SOURCES: usize = 8;
/// How long the palette may take (uv may fetch packages the first time).
const TIMEOUT: Duration = Duration::from_secs(120);

/// The canonical arguments, said in the description and in errors.
const CANONICAL: &str = r##"Canonical form: {"name": "Stanford University", "colors": ["#8C1515", "#4D4F53", "#175E54"], "sources": ["https://identity.stanford.edu/design-elements/color/"], "mode": "light"} (colors and sources are JSON arrays, not strings; {"name", "hex"} objects are accepted too)."##;

/// What the agent does next, said with every palette.
pub const NEXT: &str = "Show the user this palette (the panel shows the card and the table) and ask with ask_user, e.g. header \"Palette\", question \"Use this palette?\", options \"Yes (Recommended)\", \"Adjust\", \"Try darker\" (the same colours with mode dark), \"Use default\" (sx.deck.palette()). Then build with the chosen palette (the `json` path above): a slide deck with the lecture template, sx.deck.new(dir, palette_json=\"<json path>\", slides=[…]) (see the splinx-slides skill); a figure alone, sx.deck.use(\"<json path>\"). Never fetch or embed logos.";

pub fn definitions() -> Vec<Value> {
    vec![json!({
        "name": NAME,
        "title": "Propose palette",
        "description": format!("Turn an organisation's brand colours into a full slide-deck palette (background, text, title, header band, key-word colour, three accents, muted, grid; text pushed to WCAG contrast, hue kept) and show it to the user as a swatch card with each role's hex and RGB. Use it when slides or figures are for an organisation (a lecture at a university, a talk at a company): first search for its official brand colours (prefer brand-guideline pages), then call this with 2–5 colours, primary first, and the pages they came from. Only computes: nothing is drawn or saved in a document. Returns the palette JSON (and the path of a JSON file sx.deck.palette(path) reads), a Markdown table and the card image. Then ask the user to confirm with ask_user (Yes / Adjust / Try darker / Use default) before building. If no official colours were found, say so and pass colours inferred from the name, or skip this and use the default palette. {CANONICAL}"),
        "inputSchema": {
            "type": "object",
            "properties": {
                "name": {"type": "string", "description": "The organisation or brand, as the card shows it (\"MIT CSAIL\", \"Google\")"},
                "colors": {"type": "array", "items": {"type": "string", "description": "#RRGGBB"}, "minItems": 1, "maxItems": MAX_COLORS, "description": "The brand colours, primary first, as a JSON array of #RRGGBB strings, e.g. [\"#8C1515\", \"#4D4F53\"]; 2–5 is best"},
                "sources": {"type": "array", "items": {"type": "string", "description": "An http(s) URL"}, "maxItems": MAX_SOURCES, "description": "The pages the colours come from (brand guidelines first), a JSON array of URLs; cited on the card"},
                "mode": {"type": "string", "enum": ["light", "dark"], "description": "light (white slides, default) or dark"},
            },
            "required": ["name", "colors"],
            "additionalProperties": false,
        },
        "annotations": {"title": "Propose palette", "readOnlyHint": true, "openWorldHint": false},
    })]
}

/// Run `propose_palette`; `None` for other tools.
pub fn dispatch(b: &mut dyn Backend, name: &str, a: &Args) -> Option<Result<ToolResult, String>> {
    (name == NAME).then(|| {
        let req = Request::from_args(a)?;
        let (program, args, env) = crate::script_tools::python(b);
        propose(&req, &out_dir(&req.name), |c| crate::script_tools::run_captured(c, TIMEOUT), program, args, env)
    })
}

/// The tool's arguments, checked.
#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    pub name: String,
    /// `#RRGGBB`, upper case.
    pub colors: Vec<String>,
    /// Each colour's name, when the agent gave one (`{name, hex}`).
    pub color_names: Vec<Option<String>>,
    pub sources: Vec<String>,
    pub mode: Option<String>,
}

/// `#RGB`, `#RRGGBB` (with or without `#`) as `#RRGGBB`.
fn hex(s: &str) -> Option<String> {
    let h = s.trim().trim_start_matches('#');
    if !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    match h.len() {
        6 => Some(format!("#{}", h.to_ascii_uppercase())),
        3 => Some(format!("#{}", h.chars().flat_map(|c| [c, c]).collect::<String>().to_ascii_uppercase())),
        _ => None,
    }
}

/// Every `#RGB` / `#RRGGBB` code in `s`, in order, as `#RRGGBB` (a longer run of hex digits isn't one).
fn hex_codes(s: &str) -> Vec<String> {
    let b = s.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'#' {
            let n = b[i + 1..].iter().take_while(|c| c.is_ascii_hexdigit()).count();
            if let Some(h) = (n == 3 || n == 6).then(|| hex(&s[i + 1..i + 1 + n])).flatten() {
                out.push(h);
            }
            i += n;
        }
        i += 1;
    }
    out
}

/// The text after `key` and a colon in a dict-like `seg` (`'name': 'Cardinal Red'`, `"name":"…"`, `name: …`).
fn quoted_field(seg: &str, key: &str) -> Option<String> {
    let mut from = 0;
    while let Some(k) = seg[from..].find(key) {
        let at = from + k;
        from = at + key.len();
        let before_ok = seg[..at].chars().next_back().is_none_or(|c| !c.is_alphanumeric() && c != '_');
        let rest = seg[from..].trim_start_matches(['\'', '"', '\\']).trim_start();
        let Some(rest) = rest.strip_prefix(':').filter(|_| before_ok) else { continue };
        let rest = rest.trim_start().trim_start_matches('\\');
        let v = match rest.chars().next() {
            Some(q @ ('\'' | '"')) => rest[1..].split(q).next().unwrap_or(""),
            _ => rest.split([',', '}']).next().unwrap_or(""),
        };
        let v = v.trim_end_matches('\\').trim();
        return (!v.is_empty()).then(|| v.to_string());
    }
    None
}

/// One colour as the agent sent it: `"#8C1515"`, `{"name": "Cardinal Red", "hex": "#8C1515"}` (also `color`,
/// `value`), or a string holding one code (`"Cardinal Red #8C1515"`); `None` when it holds none.
fn color_item(v: &Value) -> Option<(Option<String>, String)> {
    match v {
        Value::String(s) => hex(s).or_else(|| hex_codes(s).into_iter().next()).map(|h| (None, h)),
        Value::Object(o) => {
            let h = ["hex", "color", "colour", "value", "code"]
                .iter()
                .find_map(|k| o.get(*k).and_then(Value::as_str).and_then(|s| hex(s).or_else(|| hex_codes(s).into_iter().next())))?;
            let name = o.get("name").and_then(Value::as_str).map(str::trim).filter(|n| !n.is_empty()).map(str::to_string);
            Some((name, h))
        }
        _ => None,
    }
}

/// `colors` in any shape seen from agents: a list of hex strings or of `{name, hex}` objects, that list
/// JSON-encoded as a string, a Python repr of it (`"[{'name': 'Cardinal Red', 'hex': '#8C1515'}, …]"`), or
/// codes in text (`"#A31F34, #8A8B8C"`, `"A31F34 8A8B8C"`). `(name, #RRGGBB)` in order; `Err` names the item
/// that holds no colour.
fn parse_colors(v: Option<&Value>) -> Result<Vec<(Option<String>, String)>, String> {
    match v {
        Some(Value::Array(items)) => items.iter().map(|c| color_item(c).ok_or_else(|| format!("`colors`: {c} isn't a #RRGGBB colour"))).collect(),
        Some(Value::String(s)) => {
            let t = s.trim();
            if let Ok(inner @ (Value::Array(_) | Value::String(_))) = serde_json::from_str::<Value>(t) {
                return parse_colors(Some(&inner));
            }
            if let Ok(o @ Value::Object(_)) = serde_json::from_str::<Value>(t) {
                return parse_colors(Some(&Value::Array(vec![o])));
            }
            if t.contains('{') {
                // A repr of dicts: each `{…}` gives a colour and maybe its name.
                return Ok(t
                    .split('{')
                    .skip(1)
                    .filter_map(|seg| {
                        let seg = seg.split('}').next().unwrap_or(seg);
                        let h = hex_codes(seg).into_iter().next()?;
                        Some((quoted_field(seg, "name"), h))
                    })
                    .collect());
            }
            if t.contains('#') {
                return Ok(hex_codes(t).into_iter().map(|h| (None, h)).collect());
            }
            let parts: Vec<&str> =
                t.split(|c: char| [',', ';', '[', ']', '\'', '"'].contains(&c) || c.is_whitespace()).filter(|c| !c.is_empty()).collect();
            parts.iter().map(|c| hex(c).map(|h| (None, h)).ok_or_else(|| format!("`colors`: {c:?} isn't a #RRGGBB colour"))).collect()
        }
        Some(Value::Object(_)) => parse_colors(Some(&Value::Array(vec![v.cloned().unwrap_or_default()]))),
        _ => Ok(vec![]),
    }
}

/// `sources` as a list of URLs, a JSON-encoded list, a Python repr of one, or URLs in text.
fn parse_sources(v: Option<&Value>) -> Result<Vec<String>, String> {
    match v {
        None | Some(Value::Null) => Ok(vec![]),
        Some(Value::Array(s)) => Ok(s.iter().map(|u| u.as_str().unwrap_or("").trim().to_string()).filter(|u| !u.is_empty()).collect()),
        Some(Value::String(s)) => {
            let t = s.trim();
            if let Ok(inner @ Value::Array(_)) = serde_json::from_str::<Value>(t) {
                return parse_sources(Some(&inner));
            }
            let urls: Vec<String> = t
                .split(|c: char| c.is_whitespace() || [',', '\'', '"', '[', ']', '<', '>'].contains(&c))
                .filter(|u| u.starts_with("https://") || u.starts_with("http://"))
                .map(str::to_string)
                .collect();
            Ok(if urls.is_empty() && !t.is_empty() { vec![t.to_string()] } else { urls })
        }
        Some(v) => Err(format!("`sources`: a list of URLs, not {v}")),
    }
}

impl Request {
    pub fn from_args(a: &Args) -> Result<Self, String> {
        let name = a.get("name").and_then(Value::as_str).map(str::trim).unwrap_or("");
        if name.is_empty() || name.chars().count() > 80 || name.chars().any(char::is_control) {
            return Err(format!("`name`: the organisation, 1–80 characters on one line. {CANONICAL}"));
        }
        let colors = parse_colors(a.get("colors"))?;
        if colors.is_empty() || colors.len() > MAX_COLORS {
            return Err(format!("`colors`: 1–{MAX_COLORS} brand colours as #RRGGBB, primary first. {CANONICAL}"));
        }
        let (color_names, colors) = colors.into_iter().unzip();
        let sources = parse_sources(a.get("sources"))?;
        if sources.len() > MAX_SOURCES {
            return Err(format!("`sources`: at most {MAX_SOURCES} URLs"));
        }
        for u in &sources {
            let ok =
                (u.starts_with("https://") || u.starts_with("http://")) && u.len() <= 500 && !u.chars().any(|c| c.is_whitespace() || c.is_control());
            if !ok {
                return Err(format!("`sources`: {u:?} isn't an http(s) URL"));
            }
        }
        let mode = match a.get("mode").and_then(Value::as_str).map(str::trim) {
            None | Some("") => None,
            Some(m @ ("light" | "dark")) => Some(m.to_string()),
            Some(m) => return Err(format!("`mode`: light or dark, not {m:?}")),
        };
        Ok(Self { name: name.to_string(), colors, color_names, sources, mode })
    }

    /// The brand colours with their names when the agent gave them: `[{"hex", "name"?}]`.
    pub fn brand_colors(&self) -> Value {
        Value::Array(
            self.colors
                .iter()
                .zip(&self.color_names)
                .map(|(h, n)| match n {
                    Some(n) => json!({"name": n, "hex": h}),
                    None => json!({"hex": h}),
                })
                .collect(),
        )
    }

    /// The arguments after the Python program's own: `-m splinx deck palette …`, writing the card
    /// and the JSON into `dir`.
    pub fn cli_args(&self, dir: &Path) -> Vec<String> {
        let mut v: Vec<String> = ["-m", "splinx", "deck", "palette", "--brand"].iter().map(|s| s.to_string()).collect();
        v.push(self.name.clone());
        v.extend(["--colors".into(), self.colors.join(",")]);
        for s in &self.sources {
            v.extend(["--source".into(), s.clone()]);
        }
        if let Some(m) = &self.mode {
            v.extend(["--mode".into(), m.clone()]);
        }
        v.extend(["--card".into(), dir.join("card.png").to_string_lossy().into_owned()]);
        v.extend(["--json".into(), dir.join("palette.json").to_string_lossy().into_owned()]);
        v
    }
}

/// A fresh folder for one palette's files (kept: the panel shows the card, a deck reads the JSON).
fn out_dir(name: &str) -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let slug: String = name.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).take(40).collect();
    let n = N.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join("splinx-palettes").join(format!("{}-{}-{n}", slug.trim_matches('-'), std::process::id()))
}

/// Run the palette CLI through `run` and gather what it wrote into the tool's result.
pub fn propose(
    req: &Request,
    dir: &Path,
    run: impl FnOnce(Command) -> Result<(Option<i32>, String, String), String>,
    program: String,
    args: Vec<String>,
    env: Vec<(String, String)>,
) -> Result<ToolResult, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("can't make {}: {e}", dir.display()))?;
    let mut c = Command::new(&program);
    c.args(&args).args(req.cli_args(dir)).envs(env).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let (code, out, err) = run(c).map_err(|e| format!("can't run {program}: {e}"))?;
    let json_path = dir.join("palette.json");
    if code != Some(0) || !json_path.is_file() {
        let all = format!("{out}\n{err}");
        let last: Vec<&str> = all.lines().filter(|l| !l.trim().is_empty()).rev().take(10).collect::<Vec<_>>().into_iter().rev().collect();
        let hint = if all.contains("invalid choice: 'deck'") || all.contains("No module named splinx.deck") || all.contains("unrecognized arguments")
        {
            " (the splinx package is older than this tool: update it)"
        } else {
            ""
        };
        return Err(format!("the palette failed{hint}:\n{}", last.join("\n")));
    }
    let palette: Value = std::fs::read_to_string(&json_path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .ok_or_else(|| format!("{} isn't palette JSON", json_path.display()))?;
    let card = dir.join("card.png");
    let png = std::fs::read(&card).ok().filter(|b| b.starts_with(b"\x89PNG"));
    let markdown = out.trim().to_string();
    let info = json!({
        "brand_colors": req.brand_colors(),
        "palette": palette,
        "markdown": markdown,
        "json": json_path.to_string_lossy(),
        "card": png.as_ref().map(|_| card.to_string_lossy()),
        "next": NEXT,
    });
    // The text first: the panel reads the card's path and the table from it.
    let mut content = vec![json!({"type": "text", "text": serde_json::to_string_pretty(&info).unwrap_or_default()})];
    if let Some(png) = png {
        content.push(json!({"type": "image", "data": splinx_format::base64_encode(&png), "mimeType": "image/png"}));
    }
    Ok(ToolResult { content, is_error: false })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(v: Value) -> Args {
        v.as_object().cloned().unwrap()
    }

    #[test]
    fn the_schema_says_what_the_agent_needs() {
        let d = &definitions()[0];
        assert_eq!(d["name"], NAME);
        assert_eq!(d["annotations"]["readOnlyHint"], true);
        assert_eq!(d["inputSchema"]["required"], json!(["name", "colors"]));
        assert_eq!(d["inputSchema"]["properties"]["mode"]["enum"], json!(["light", "dark"]));
        let desc = d["description"].as_str().unwrap();
        for needle in ["brand colours", "ask_user", "2–5", "primary first", "Only computes", "default palette"] {
            assert!(desc.contains(needle), "{needle}");
        }
        assert!(crate::tools::tool_definitions().iter().any(|t| t["name"] == NAME), "listed in tools/list");
    }

    #[test]
    fn arguments_are_checked_and_normalised() {
        let r = Request::from_args(&args(
            json!({"name": " MIT CSAIL ", "colors": ["#a31f34", "8A8B8C", "#fff"], "sources": ["https://brand.mit.edu/color"], "mode": "dark"}),
        ))
        .unwrap();
        assert_eq!(
            r,
            Request {
                name: "MIT CSAIL".into(),
                colors: vec!["#A31F34".into(), "#8A8B8C".into(), "#FFFFFF".into()],
                color_names: vec![None; 3],
                sources: vec!["https://brand.mit.edu/color".into()],
                mode: Some("dark".into())
            }
        );
        let r = Request::from_args(&args(json!({"name": "Acme Lab", "colors": "#1B1B1B, #00C2A8"}))).unwrap();
        assert_eq!((r.colors.len(), r.mode, r.sources.len()), (2, None, 0), "a list sent as text");
        for (bad, why) in [
            (json!({"colors": ["#000000"]}), "name"),
            (json!({"name": "X", "colors": []}), "colors"),
            (json!({"name": "X", "colors": ["red"]}), "isn't a #RRGGBB"),
            (json!({"name": "X", "colors": ["#12345"]}), "isn't a #RRGGBB"),
            (json!({"name": "X", "colors": vec!["#000000"; 9]}), "colors"),
            (json!({"name": "X", "colors": ["#000000"], "sources": ["file:///etc/passwd"]}), "http(s)"),
            (json!({"name": "X", "colors": ["#000000"], "sources": ["https://a b"]}), "http(s)"),
            (json!({"name": "X", "colors": ["#000000"], "mode": "sepia"}), "light or dark"),
            (json!({"name": "a\nb", "colors": ["#000000"]}), "name"),
        ] {
            let e = Request::from_args(&args(bad.clone())).unwrap_err();
            assert!(e.contains(why), "{bad}: {e}");
        }
    }

    const STANFORD: [&str; 5] = ["#8C1515", "#B1040E", "#4D4F53", "#175E54", "#D2C295"];
    const NAMES: [&str; 5] = ["Cardinal Red", "Digital Red", "Cool Grey", "Palo Alto", "Sandstone"];
    const URLS: [&str; 2] =
        ["https://identity.stanford.edu/design-elements/color/", "https://alumni.stanford.edu/identity-guide/design-elements/color/"];

    fn stanford(colors: Value, sources: Value) -> Request {
        Request::from_args(&args(json!({"name": "Stanford University", "colors": colors, "sources": sources, "mode": "dark"})))
            .unwrap_or_else(|e| panic!("{colors} / {sources}: {e}"))
    }

    /// Every shape agents were seen sending `colors` in gives the same colours, in order, with the names
    /// kept when they were given.
    #[test]
    fn colors_in_every_shape() {
        let objects: Vec<Value> = NAMES.iter().zip(STANFORD).map(|(n, h)| json!({"name": n, "hex": h})).collect();
        let repr =
            format!("[{}]", NAMES.iter().zip(STANFORD).map(|(n, h)| format!("{{'name': '{n}', 'hex': '{h}'}}")).collect::<Vec<_>>().join(", "));
        let named = Some(NAMES.map(|n| Some(n.to_string())).to_vec());
        for (colors, names) in [
            (json!(STANFORD), None),
            (json!(STANFORD.map(|h| h.to_lowercase())), None),
            (Value::Array(objects.clone()), named.clone()),
            (json!(serde_json::to_string(&STANFORD).unwrap()), None),
            (json!(serde_json::to_string(&objects).unwrap()), named.clone()),
            (json!(repr), named.clone()),
            (json!(format!("[{}]", STANFORD.map(|h| format!("'{h}'")).join(", "))), None),
            (json!(STANFORD.join(", ")), None),
            (json!(STANFORD.map(|h| &h[1..]).join(" ")), None),
            (json!(NAMES.iter().zip(STANFORD).map(|(n, h)| format!("{n} {h}")).collect::<Vec<_>>()), None),
            (json!(NAMES.iter().zip(STANFORD).map(|(n, h)| json!({"name": n, "color": h})).collect::<Vec<_>>()), named.clone()),
        ] {
            let r = stanford(colors.clone(), json!(URLS));
            assert_eq!(r.colors, STANFORD.map(String::from).to_vec(), "{colors}");
            assert_eq!(r.color_names, names.clone().unwrap_or(vec![None; 5]), "{colors}");
        }
        let r = stanford(Value::Array(objects), json!(URLS));
        assert_eq!(r.brand_colors()[0], json!({"name": "Cardinal Red", "hex": "#8C1515"}));
        assert_eq!(r.cli_args(Path::new("o"))[7], STANFORD.join(","), "the CLI gets the hex codes");
        let r = stanford(json!(["#8C1515"]), Value::Null);
        assert_eq!(r.brand_colors(), json!([{"hex": "#8C1515"}]));
        for (bad, why) in [
            (json!([{"name": "Cardinal Red"}]), "isn't a #RRGGBB"),
            (json!("[{'name': 'Cardinal Red'}]"), "1–8 brand colours"),
            (json!("cardinal, grey"), "isn't a #RRGGBB"),
            (json!(["#8C15150"]), "isn't a #RRGGBB"),
        ] {
            let e = Request::from_args(&args(json!({"name": "X", "colors": bad}))).unwrap_err();
            assert!(e.contains(why), "{bad}: {e}");
        }
    }

    #[test]
    fn sources_as_a_list_or_a_string() {
        for sources in
            [json!(URLS), json!(serde_json::to_string(&URLS).unwrap()), json!(format!("['{}', '{}']", URLS[0], URLS[1])), json!(URLS.join(", "))]
        {
            assert_eq!(stanford(json!(STANFORD), sources.clone()).sources, URLS.map(String::from).to_vec(), "{sources}");
        }
        assert_eq!(stanford(json!(STANFORD), json!(URLS[0])).sources, vec![URLS[0].to_string()]);
        assert_eq!(stanford(json!(STANFORD), json!("[]")).sources, Vec::<String>::new());
        let e = Request::from_args(&args(json!({"name": "X", "colors": ["#000000"], "sources": "the brand page"}))).unwrap_err();
        assert!(e.contains("http(s)"), "{e}");
    }

    /// The transcript's calls: the first without `name` (the error shows the canonical form), then
    /// objects, then JSON strings for both lists: all but the first give the palette.
    #[test]
    fn errors_and_the_description_show_the_canonical_form() {
        let e = Request::from_args(&args(json!({"colors": STANFORD}))).unwrap_err();
        assert!(e.contains("Canonical form") && e.contains(r##""colors": ["#8C1515""##), "{e}");
        let desc = definitions()[0]["description"].as_str().unwrap().to_string();
        assert!(desc.contains(CANONICAL));
        let canonical: Value = serde_json::from_str(CANONICAL.trim_start_matches("Canonical form: ").split(" (").next().unwrap()).unwrap();
        assert!(Request::from_args(canonical.as_object().unwrap()).is_ok(), "the example itself is valid");
    }

    #[test]
    fn the_cli_gets_one_argument_per_value() {
        let r = Request {
            name: "Google; rm -rf".into(),
            colors: vec!["#4285F4".into(), "#EA4335".into()],
            color_names: vec![None, None],
            sources: vec!["https://a.com/x?a=1&b=2".into()],
            mode: Some("light".into()),
        };
        let dir = Path::new("out");
        let a = r.cli_args(dir);
        let card = dir.join("card.png").to_string_lossy().into_owned();
        let json_file = dir.join("palette.json").to_string_lossy().into_owned();
        let want = [
            "-m",
            "splinx",
            "deck",
            "palette",
            "--brand",
            "Google; rm -rf",
            "--colors",
            "#4285F4,#EA4335",
            "--source",
            "https://a.com/x?a=1&b=2",
            "--mode",
            "light",
            "--card",
            &card,
            "--json",
            &json_file,
        ];
        assert_eq!(a, want, "no shell: the name stays one argument");
    }

    fn temp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("splinx-palette-test-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    /// A fake Python: checks the command line, writes the JSON and a PNG, prints the table.
    #[test]
    fn a_run_returns_the_json_the_table_and_the_card() {
        let dir = temp("ok");
        let req =
            Request::from_args(&args(json!({"name": "MIT", "colors": ["#A31F34", "#8A8B8C"], "sources": ["https://brand.mit.edu/color"]}))).unwrap();
        let png = b"\x89PNG\r\n\x1a\nfake".to_vec();
        let d2 = dir.clone();
        let r = propose(
            &req,
            &dir,
            |c| {
                let got: Vec<String> = c.get_args().map(|a| a.to_string_lossy().into_owned()).collect();
                assert_eq!(c.get_program(), "py");
                assert_eq!(&got[..5], ["-u", "-m", "splinx", "deck", "palette"]);
                assert!(c.get_envs().any(|(k, v)| k == "PYTHONPATH" && v == Some("pkg".as_ref())));
                std::fs::write(d2.join("palette.json"), r##"{"main": "#A31F34", "rgb": {"main": [163, 31, 52]}, "brand": "MIT"}"##).unwrap();
                std::fs::write(d2.join("card.png"), &png).unwrap();
                Ok((Some(0), "| Role | Hex | RGB |\n|---|---|---|\n| main | `#A31F34` | 163, 31, 52 |\n".into(), String::new()))
            },
            "py".into(),
            vec!["-u".into()],
            vec![("PYTHONPATH".into(), "pkg".into())],
        )
        .unwrap();
        assert!(!r.is_error);
        assert_eq!(r.content.len(), 2);
        let info: Value = serde_json::from_str(r.content[0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(info["palette"]["rgb"]["main"], json!([163, 31, 52]));
        assert!(info["markdown"].as_str().unwrap().contains("`#A31F34`"));
        assert_eq!(info["card"].as_str().map(PathBuf::from), Some(dir.join("card.png")));
        assert!(info["next"].as_str().unwrap().contains("ask_user"));
        assert_eq!(r.content[1]["type"], "image");
        assert_eq!(r.content[1]["mimeType"], "image/png");
        assert_eq!(r.content[1]["data"], splinx_format::base64_encode(b"\x89PNG\r\n\x1a\nfake"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_failed_run_says_why() {
        let dir = temp("fail");
        let req = Request::from_args(&args(json!({"name": "X", "colors": ["#000000"]}))).unwrap();
        let e = propose(
            &req,
            &dir,
            |_| Ok((Some(2), String::new(), "usage: python -m splinx\nerror: argument cmd: invalid choice: 'deck'".into())),
            "py".into(),
            vec![],
            vec![],
        )
        .unwrap_err();
        assert!(e.contains("older than this tool") && e.contains("invalid choice"), "{e}");
        let e = propose(&req, &dir, |_| Err("No such file".into()), "py".into(), vec![], vec![]).unwrap_err();
        assert!(e.starts_with("can't run py"), "{e}");
        // Exit 0 without the JSON: no palette, said so; without a card: the JSON alone.
        assert!(propose(&req, &dir, |_| Ok((Some(0), String::new(), String::new())), "py".into(), vec![], vec![]).is_err());
        let d2 = dir.clone();
        let r = propose(
            &req,
            &dir,
            move |_| {
                std::fs::write(d2.join("palette.json"), "{}").unwrap();
                Ok((Some(0), String::new(), String::new()))
            },
            "py".into(),
            vec![],
            vec![],
        );
        let r = r.unwrap();
        assert_eq!(r.content.len(), 1, "no image without a card");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The confirmation the result asks for goes through `ask_user` as it is: its options fit the
    /// card (2–4, the recommendation first) and the user's choice comes back.
    #[test]
    fn the_confirmation_is_an_ask_user_card() {
        for o in ["\"Use this palette?\"", "\"Yes (Recommended)\"", "\"Adjust\"", "\"Try darker\"", "\"Use default\""] {
            assert!(NEXT.contains(o), "{o}");
        }
        struct App(Vec<Value>);
        impl Backend for App {
            fn call(&mut self, _m: &str, p: Value) -> Result<Value, String> {
                self.0.push(p.clone());
                match p["command"].as_str().unwrap_or("") {
                    "agent.ask" => Ok(json!({"id": 1})),
                    "agent.askStatus" => Ok(
                        json!({"state": "answered", "answers": [{"question": "Use this palette?", "answer": "Try darker"}], "summary": "Try darker"}),
                    ),
                    c => Err(format!("unexpected {c}")),
                }
            }
            fn has_ui(&self) -> bool {
                true
            }
            fn describe(&self) -> String {
                "ask test".into()
            }
        }
        let options: Vec<Value> = ["Yes (Recommended)", "Adjust", "Try darker", "Use default"].iter().map(|l| json!({"label": l})).collect();
        let call = args(json!({"questions": [{"header": "Palette", "question": "Use this palette?", "options": options}]}));
        let schema = &crate::ask_tool::definitions()[0]["inputSchema"]["properties"]["questions"]["items"]["properties"]["options"];
        assert!(options.len() as u64 <= schema["maxItems"].as_u64().unwrap() && options.len() as u64 >= schema["minItems"].as_u64().unwrap());
        let mut app = App(vec![]);
        let r = crate::tools::call_tool(&mut app, "ask_user", &Value::Object(call));
        let text = r.content[0]["text"].as_str().unwrap();
        let v: Value = serde_json::from_str(text).unwrap();
        assert_eq!((v["state"].as_str(), v["summary"].as_str()), (Some("answered"), Some("Try darker")), "{v}");
        assert_eq!(app.0[0]["params"]["questions"][0]["options"][2]["label"], "Try darker");
    }

    /// The real package through the Python on the PATH (skipped without one, or without numpy).
    #[test]
    fn the_real_package_makes_a_card() {
        let package = concat!(env!("CARGO_MANIFEST_DIR"), "/../../clients/python");
        let python = std::env::var("SPLINX_TEST_PYTHON").unwrap_or_else(|_| "python3".into());
        let dir = temp("real");
        let req = Request::from_args(&args(
            json!({"name": "MIT CSAIL", "colors": ["#A31F34", "#8A8B8C"], "sources": ["https://brand.mit.edu/color"], "mode": "light"}),
        ))
        .unwrap();
        let r = propose(&req, &dir, |c| crate::script_tools::run_captured(c, TIMEOUT), python, vec![], vec![("PYTHONPATH".into(), package.into())]);
        match r {
            Ok(r) => {
                let info: Value = serde_json::from_str(r.content[0]["text"].as_str().unwrap()).unwrap();
                assert_eq!(info["palette"]["main"], "#A31F34");
                assert_eq!(info["palette"]["rgb"]["main"], json!([163, 31, 52]));
                assert_eq!(info["palette"]["sources"], json!(["https://brand.mit.edu/color"]));
                assert!(info["markdown"].as_str().unwrap().contains("| main | `#A31F34` | 163, 31, 52 |"), "{info}");
                assert_eq!(r.content[1]["type"], "image");
            }
            Err(e) if ["No module named", "can't run"].iter().any(|n| e.contains(n)) => {}
            Err(e) => panic!("{e}"),
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_tool_dispatches_and_rejects_bad_arguments_before_running() {
        let mut h = crate::Headless::with_document();
        assert!(dispatch(&mut h, "other", &Args::new()).is_none());
        let r = dispatch(&mut h, NAME, &args(json!({"name": "X", "colors": ["nope"]}))).unwrap();
        assert!(r.unwrap_err().contains("#RRGGBB"));
    }
}
