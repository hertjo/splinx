//! The agent panel's workspace: the folder an agent session works in by default
//! (`<support>/Agent Workspace`), with a generated `CLAUDE.md` (what Splinx is, the packs, the
//! workflow, the quality checklist and the house style) and Agent Skills in `.claude/skills/`,
//! which agents that read project instructions load from their working folder. The house style is
//! `<support>/style.json` (named palette colours, backgrounds, fonts, what to avoid, rules): the
//! Python package reads it too (`sx.style_profile()`).

use std::path::{Path, PathBuf};

use serde_json::Value;

/// The project instructions, before the house style is filled in.
const PROJECT: &str = include_str!("agent/project.md");
/// The house style a new profile starts with.
pub const DEFAULT_STYLE: &str = include_str!("agent/style.json");
/// The skills: their folder name and `SKILL.md`.
pub const SKILLS: &[(&str, &str)] = &[
    ("splinx-figures", include_str!("agent/skills/splinx-figures.md")),
    ("splinx-animation", include_str!("agent/skills/splinx-animation.md")),
    ("splinx-motion", include_str!("agent/skills/splinx-motion.md")),
    ("splinx-chemistry", include_str!("agent/skills/splinx-chemistry.md")),
    ("splinx-math", include_str!("agent/skills/splinx-math.md")),
    ("splinx-math-prob", include_str!("agent/skills/splinx-math-prob.md")),
    ("splinx-math-motion", include_str!("agent/skills/splinx-math-motion.md")),
    ("splinx-math-complex", include_str!("agent/skills/splinx-math-complex.md")),
    ("splinx-math-linear", include_str!("agent/skills/splinx-math-linear.md")),
    ("splinx-math-geometry", include_str!("agent/skills/splinx-math-geometry.md")),
    ("splinx-math-flows", include_str!("agent/skills/splinx-math-flows.md")),
    ("splinx-slides", include_str!("agent/skills/splinx-slides.md")),
    ("splinx-3d", include_str!("agent/skills/splinx-3d.md")),
    ("splinx-narration", include_str!("agent/skills/splinx-narration.md")),
];
/// The workspace's Claude Code settings: the searches that would walk the user's protected folders (each one a
/// macOS permission dialog in Splinx's name) and the private data folders figures never need are denied.
pub const SETTINGS: &str = r#"{
  "permissions": {
    "deny": [
      "Bash(find / :*)",
      "Bash(find /Users :*)",
      "Bash(find /Users/ :*)",
      "Bash(find /System/Volumes/Data :*)",
      "Bash(find /Volumes :*)",
      "Bash(find ~ :*)",
      "Bash(find ~/ :*)",
      "Bash(find $HOME :*)",
      "Bash(mdfind:*)",
      "Bash(locate:*)",
      "Bash(ls -R ~:*)",
      "Bash(du ~:*)",
      "Read(~/Music/**)",
      "Read(~/Pictures/Photos Library.photoslibrary/**)",
      "Read(~/Library/Mail/**)",
      "Read(~/Library/Messages/**)",
      "Read(~/Library/Calendars/**)",
      "Read(~/Library/Application Support/AddressBook/**)",
      "Read(~/Library/Safari/**)",
      "Read(~/Library/Mobile Documents/**)"
    ]
  }
}
"#;

/// Where Splinx's own files are on this computer, for the project instructions (so an agent never has to search
/// for them): the `splinx` Python package, the command the Script panel runs Python with, and `splinx-cli`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Machine {
    pub package: Option<String>,
    pub python: Option<String>,
    pub cli: Option<String>,
}

impl Machine {
    /// The project instructions' "This computer" section.
    pub fn markdown(&self) -> String {
        let mut out = String::new();
        match &self.package {
            Some(p) => {
                out += &format!(
                    "- The `splinx` Python package: `{p}`; its examples: `{p}/examples` (`find_examples` and `get_example` \
                 search and read them).\n"
                )
            }
            None => out += "- `find_examples`, `get_example` and `python_help` reach the `splinx` package and its examples.\n",
        }
        if let Some(py) = &self.python {
            let pp = self.package.as_deref().map(|p| format!("PYTHONPATH=\"{p}\" ")).unwrap_or_default();
            out += &format!("- Python, as the Script panel runs it: `{pp}{py}` (prefer `script_run`).\n");
        }
        if let Some(cli) = &self.cli {
            out += &format!("- The headless engine: `{cli}` (set `SPLINX_CLI` to it when running Python yourself).\n");
        }
        out += "- Your working folder is this workspace: keep scripts, data and outputs here.";
        out
    }
}

/// The workspace's folder name in the support folder.
pub const WORKSPACE: &str = "Agent Workspace";
/// The house style's file name in the support folder.
pub const STYLE_FILE: &str = "style.json";

/// Where Splinx keeps its preferences: `$SPLINX_SUPPORT_DIR` when set, else
/// `~/Library/Application Support/Splinx` (macOS), `%APPDATA%\Splinx` (Windows),
/// `$XDG_CONFIG_HOME/splinx` or `~/.config/splinx` (elsewhere).
pub fn support_dir() -> Option<PathBuf> {
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    if let Some(dir) = var("SPLINX_SUPPORT_DIR") {
        return Some(dir);
    }
    if cfg!(target_os = "macos") {
        var("HOME").map(|h| h.join("Library/Application Support/Splinx"))
    } else if cfg!(windows) {
        var("APPDATA").map(|a| a.join("Splinx"))
    } else {
        var("XDG_CONFIG_HOME").or_else(|| var("HOME").map(|h| h.join(".config"))).map(|c| c.join("splinx"))
    }
}

/// The default agent working folder.
pub fn workspace_dir() -> Option<PathBuf> {
    support_dir().map(|d| d.join(WORKSPACE))
}

/// The house style's file.
pub fn style_path() -> Option<PathBuf> {
    support_dir().map(|d| d.join(STYLE_FILE))
}

/// The house style in `path`, written with [`DEFAULT_STYLE`] first when there is none. A file
/// that can't be read as JSON is left alone and the default is used.
pub fn load_style(path: &Path) -> Value {
    let default = || serde_json::from_str(DEFAULT_STYLE).unwrap_or(Value::Null);
    match std::fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text).unwrap_or_else(|_| default()),
        Err(_) => {
            if let Some(dir) = path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let _ = std::fs::write(path, DEFAULT_STYLE);
            default()
        }
    }
}

/// `#rrggbb` (any case), nothing else.
fn is_hex(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}

fn colours(v: Option<&Value>) -> Vec<(String, String)> {
    v.and_then(Value::as_object)
        .map(|o| o.iter().filter_map(|(k, v)| v.as_str().filter(|h| is_hex(h)).map(|h| (k.clone(), h.to_uppercase()))).collect())
        .unwrap_or_default()
}

fn strings(v: Option<&Value>) -> Vec<String> {
    match v {
        Some(Value::String(s)) if !s.trim().is_empty() => vec![s.trim().to_string()],
        Some(Value::Array(a)) => a.iter().filter_map(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect(),
        _ => vec![],
    }
}

/// The house style as Markdown, for the project instructions.
pub fn style_markdown(style: &Value) -> String {
    let mut out = String::new();
    let list = |title: &str, items: &[(String, String)]| -> String {
        if items.is_empty() {
            return String::new();
        }
        let row: Vec<String> = items.iter().map(|(n, h)| format!("`{n}` {h}")).collect();
        format!("- **{title}:** {}\n", row.join(", "))
    };
    let palette = colours(style.get("palette"));
    out += &list("Palette", &palette);
    out += &list("Backgrounds", &colours(style.get("backgrounds")));
    if let Some(fonts) = style.get("fonts").and_then(Value::as_object).filter(|f| !f.is_empty()) {
        let row: Vec<String> = fonts.iter().filter_map(|(k, v)| Some(format!("{k}: {}", v.as_str()?))).collect();
        out += &format!("- **Fonts:** {}\n", row.join("; "));
    }
    for a in strings(style.get("avoid")) {
        out += &format!("- **Avoid:** {a}\n");
    }
    for r in strings(style.get("rules")) {
        out += &format!("- {r}\n");
    }
    if out.is_empty() {
        return "No house style is set: use the user's colours, else a restrained palette of your choice.\n".into();
    }
    if !palette.is_empty() {
        out += "\nUse these colours by name in scripts: `pal = sx.Palette.profile()` then `pal.navy`, or the hex values.\n";
    }
    out
}

/// The project instructions with this house style and this computer's paths.
pub fn project_markdown(style: &Value, style_path: &str, machine: &Machine) -> String {
    PROJECT.replace("{{STYLE_PATH}}", style_path).replace("{{STYLE}}", style_markdown(style).trim_end()).replace("{{MACHINE}}", &machine.markdown())
}

/// Further files of a skill (its folder, the file's name, its text): references the skill's SKILL.md points to.
pub const SKILL_FILES: &[(&str, &str, &str)] = &[("splinx-narration", "reference.md", include_str!("agent/skills/splinx-narration-reference.md"))];

/// Every file the workspace holds, relative to it: `CLAUDE.md`, `AGENTS.md` (the same text, for
/// agents that read that name), the settings ([`SETTINGS`]) and each skill's `.claude/skills/<name>/SKILL.md`.
pub fn workspace_files(style: &Value, style_path: &str, machine: &Machine) -> Vec<(PathBuf, String)> {
    let project = project_markdown(style, style_path, machine);
    let mut files = vec![
        (PathBuf::from("CLAUDE.md"), project.clone()),
        (PathBuf::from("AGENTS.md"), project),
        (PathBuf::from(".claude/settings.json"), SETTINGS.to_string()),
    ];
    for (name, text) in SKILLS {
        files.push((Path::new(".claude/skills").join(name).join("SKILL.md"), text.to_string()));
    }
    for (name, file, text) in SKILL_FILES {
        files.push((Path::new(".claude/skills").join(name).join(file), text.to_string()));
    }
    files
}

/// Create the workspace in `dir` (when missing) and bring its generated files up to date with the
/// house style in `style_path`; files already up to date aren't written.
pub fn ensure_workspace(dir: &Path, style_path: &Path, machine: &Machine) -> Result<(), String> {
    let style = load_style(style_path);
    for (rel, text) in workspace_files(&style, &style_path.to_string_lossy(), machine) {
        let path = dir.join(&rel);
        if std::fs::read_to_string(&path).is_ok_and(|old| old == text) {
            continue;
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("can't create {}: {e}", parent.display()))?;
        }
        std::fs::write(&path, text).map_err(|e| format!("can't write {}: {e}", path.display()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_style_is_rendered_into_the_project_instructions() {
        let style: Value = serde_json::from_str(DEFAULT_STYLE).unwrap();
        let md = project_markdown(&style, "/s/style.json", &Machine::default());
        for needle in ["`navy` #0500B5", "`violet` #6B67EE", "`deep` #2B1A7D", "#0B0A1F", "#08072A", "orange", "AI text slop", "/s/style.json"] {
            assert!(md.contains(needle), "{needle}");
        }
        assert!(!md.contains("{{"), "every placeholder is filled");
        for pack in ["anim", "plot", "geo", "three", "cs", "physics", "chem", "math"] {
            assert!(md.contains(&format!("| {pack} |")), "{pack}");
        }
        for (name, _) in SKILLS {
            assert!(md.contains(&format!("`{name}`")), "the project instructions name the skill {name}");
        }
        for needle in ["chem.Unfold", "chem.textbook", "sm.Matrix", "script_run", "timeline_export", "ask_user", "(Recommended)"] {
            assert!(md.contains(needle), "{needle}");
        }
    }

    #[test]
    fn the_workspace_knows_where_things_are_and_never_searches_the_disk() {
        let m = Machine {
            package: Some("/A/Splinx.app/Contents/Resources/python".into()),
            python: Some("uv run --with numpy --with pillow python".into()),
            cli: Some("/A/Splinx.app/Contents/MacOS/splinx-cli".into()),
        };
        let md = project_markdown(&Value::Null, "/s/style.json", &m);
        for needle in [
            "`/A/Splinx.app/Contents/Resources/python/examples`",
            "PYTHONPATH=\"/A/Splinx.app/Contents/Resources/python\" uv run",
            "`/A/Splinx.app/Contents/MacOS/splinx-cli`",
            "no `find /`",
            "`ask_user`",
        ] {
            assert!(md.contains(needle), "{needle} in {md}");
        }
        assert!(!project_markdown(&Value::Null, "/s", &Machine::default()).contains("{{"));
        let settings: Value = serde_json::from_str(SETTINGS).unwrap();
        let deny: Vec<&str> = settings["permissions"]["deny"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
        for rule in ["Bash(find / :*)", "Bash(find ~ :*)", "Bash(mdfind:*)", "Read(~/Music/**)", "Read(~/Library/Mail/**)"] {
            assert!(deny.contains(&rule), "{rule}");
        }
        let files = workspace_files(&Value::Null, "/s", &m);
        assert!(files.iter().any(|(p, t)| p == Path::new(".claude/settings.json") && t == SETTINGS));
    }

    #[test]
    fn bad_colours_and_empty_styles_are_handled() {
        let md = style_markdown(&serde_json::json!({"palette": {"ok": "#abcdef", "bad": "orange", "short": "#abc"}}));
        assert!(md.contains("`ok` #ABCDEF") && !md.contains("bad") && !md.contains("short"), "{md}");
        assert!(style_markdown(&Value::Null).contains("No house style"));
    }

    #[test]
    fn skills_have_frontmatter_and_stay_short() {
        for (name, text) in SKILLS {
            let front = text.strip_prefix("---\n").and_then(|t| t.split_once("\n---\n")).map(|(f, _)| f).expect(name);
            assert!(front.contains(&format!("name: {name}\n")), "{name}");
            assert!(front.lines().any(|l| l.starts_with("description: ") && l.len() > 60), "{name}");
            let words = text.split_whitespace().count();
            assert!(words <= 520, "{name}: {words} words");
        }
    }

    /// Every complex-function command is in the skill the agent reads for them, and the maths skill points to it.
    #[test]
    fn the_complex_skill_covers_every_math_command() {
        let (_, text) = SKILLS.iter().find(|(n, _)| *n == "splinx-math-complex").expect("splinx-math-complex is bundled");
        let math: Vec<&str> = crate::cmd::math::specs().iter().map(|c| c.id).collect();
        assert!(math.len() >= 5, "{math:?}");
        for id in math {
            assert!(text.contains(&format!("`{id}")), "{id} missing from splinx-math-complex");
        }
        for needle in ["effect:math.domainColor:/a", "effect:math.conformalMap:/t", "anim.renderFrames"] {
            assert!(text.contains(needle), "{needle}");
        }
        let (_, maths) = SKILLS.iter().find(|(n, _)| *n == "splinx-math").expect("splinx-math is bundled");
        assert!(maths.contains("splinx-math-complex"));
    }

    /// Every linear-map command is in the skill the agent reads for them, every `math.*` command is in one of the two
    /// native maths skills, and the maths skill points to it.
    #[test]
    fn the_linear_skill_covers_every_linear_map_command() {
        let (_, text) = SKILLS.iter().find(|(n, _)| *n == "splinx-math-linear").expect("splinx-math-linear is bundled");
        let linear: Vec<&str> = crate::cmd::linear::specs().iter().map(|c| c.id).collect();
        assert!(linear.len() >= 6, "{linear:?}");
        for id in &linear {
            assert!(text.contains(&format!("`{id}")), "{id} missing from splinx-math-linear");
        }
        for needle in ["effect:math.linearMap:/step", "effect:math.linearMap:/a", "anim.renderFrames", "`auto`", "`polar`", "`exp`"] {
            assert!(text.contains(needle), "{needle}");
        }
        let complex: Vec<&str> = crate::cmd::math::specs().iter().map(|c| c.id).collect();
        // constructions and proofs have their own skill
        let geometry: Vec<&str> = crate::cmd::construction::specs().iter().chain(crate::cmd::proof::specs().iter()).map(|c| c.id).collect();
        // flows get their own skill
        let flows: Vec<&str> = crate::cmd::flows::specs().iter().map(|c| c.id).collect();
        for id in crate::cmd::command_specs().iter().map(|c| c.id).filter(|id| id.starts_with("math.")) {
            assert!(
                linear.contains(&id) || complex.contains(&id) || geometry.contains(&id) || flows.contains(&id),
                "{id} is in no maths skill's command list"
            );
        }
        let (_, maths) = SKILLS.iter().find(|(n, _)| *n == "splinx-math").expect("splinx-math is bundled");
        assert!(maths.contains("splinx-math-linear"));
    }

    /// Every flow command is in the skill the agent reads for them, with the keys that animate a portrait, particles and
    /// an attractor, and the maths skill points to it.
    #[test]
    fn the_flows_skill_covers_every_flow_command() {
        let (_, text) = SKILLS.iter().find(|(n, _)| *n == "splinx-math-flows").expect("splinx-math-flows is bundled");
        let ids: Vec<&str> = crate::cmd::flows::specs().iter().map(|c| c.id).collect();
        assert!(ids.len() >= 8, "{ids:?}");
        for id in &ids {
            assert!(text.contains(&format!("`{id}")), "{id} missing from splinx-math-flows");
        }
        for needle in [
            "effect:math.field:/damping",
            "effect:math.fieldPart:/draw",
            "effect:math.flow3d:/rho",
            "effect:threeD.scene:/rotateZ",
            "anim.renderFrames",
            "`pendulum`",
            "`lorenz`",
            "`rossler`",
            "rk4|rk45",
        ] {
            assert!(text.contains(needle), "{needle}");
        }
        for p in splinx_math::field::PRESETS {
            assert!(text.contains(&format!("`{}`", p.name)), "preset {} missing", p.name);
        }
        let (_, maths) = SKILLS.iter().find(|(n, _)| *n == "splinx-math").expect("splinx-math is bundled");
        assert!(maths.contains("splinx-math-flows"));
    }

    /// Every construction and proof command is in the skill the agent reads for them, with the keys that move and
    /// reveal a figure, and the maths skill points to it.
    #[test]
    fn the_geometry_skill_covers_every_construction_and_proof_command() {
        let (_, text) = SKILLS.iter().find(|(n, _)| *n == "splinx-math-geometry").expect("splinx-math-geometry is bundled");
        let ids: Vec<&str> = crate::cmd::construction::specs().iter().chain(crate::cmd::proof::specs().iter()).map(|c| c.id).collect();
        assert!(ids.len() >= 9, "{ids:?}");
        for id in &ids {
            assert!(text.contains(&format!("`{id}")), "{id} missing from splinx-math-geometry");
        }
        for needle in [
            "effect:math.construction:/objects/A/x",
            "effect:math.constructionPart:/draw",
            "anim.renderFrames",
            "`intersect",
            "`tangent",
            "`locus",
            "thales|angleSum|pythagoras|inscribedAngle",
        ] {
            assert!(text.contains(needle), "{needle}");
        }
        let (_, maths) = SKILLS.iter().find(|(n, _)| *n == "splinx-math").expect("splinx-math is bundled");
        assert!(maths.contains("splinx-math-geometry"));
    }

    #[test]
    fn the_animation_skill_checks_layout_with_a_quick_run_first() {
        let (_, text) = SKILLS.iter().find(|(n, _)| *n == "splinx-animation").expect("splinx-animation is bundled");
        let quick = text.find("`quick: true`").expect("the quick preview");
        assert!(quick < text.find("3. **Review**").unwrap(), "before the review");
        assert!(text[quick..].contains("then one full run"));
    }

    #[test]
    fn the_motion_skill_covers_editable_motion_and_the_animation_skill_points_to_it() {
        let (_, motion) = SKILLS.iter().find(|(n, _)| *n == "splinx-motion").expect("splinx-motion is bundled");
        for needle in ["persist as p", "`anim.setKey", "`anim.setExpression", "`anim.renderFrames", "`anim.export", "since('agent')", "sc.at_word"] {
            assert!(motion.contains(needle), "{needle}");
        }
        let review = motion.find("**Review**").expect("a review step");
        assert!(review < motion.find("**Export**").expect("an export step"), "review before export");
        let (_, animation) = SKILLS.iter().find(|(n, _)| *n == "splinx-animation").unwrap();
        assert!(animation.contains("`splinx-motion`"), "the per-frame skill sends editable motion to the motion skill");
    }

    #[test]
    fn the_slides_skill_has_the_brand_palette_flow() {
        let (_, text) = SKILLS.iter().find(|(n, _)| *n == "splinx-slides").expect("splinx-slides is bundled");
        let flow = text.split_once("## Brand palette").map(|(_, f)| f.split("\n## ").next().unwrap_or(f)).expect("a Brand palette section");
        for needle in [
            "official brand colours",
            "brand-guideline pages",
            "cite them",
            "`propose_palette`",
            "2–5 colours",
            "`ask_user`",
            "Use this palette?",
            "never fetch or embed logos",
            "Nothing official found",
            "permission",
        ] {
            assert!(flow.contains(needle), "{needle}: {flow}");
        }
        let words = flow.split_whitespace().count();
        assert!(words <= 140, "the flow stays short: {words} words");
        let (_, figures) = SKILLS.iter().find(|(n, _)| *n == "splinx-figures").unwrap();
        assert!(figures.contains("`splinx-slides` (Brand palette)"));
    }

    /// Decks always come from the lecture template: the skill says so first and shows the recipe.
    #[test]
    fn the_slides_skill_makes_decks_from_the_template() {
        let (_, text) = SKILLS.iter().find(|(n, _)| *n == "splinx-slides").expect("splinx-slides is bundled");
        let first =
            text.split_once("## The deck is always the template").map(|(_, f)| f.split("\n## ").next().unwrap_or(f)).expect("the template section");
        for needle in [
            "ALWAYS create it with `sx.deck.new(...)`",
            "python -m splinx deck new",
            "title slide, band header, logo placement, fonts",
            "Never draw title slides, headers or footers yourself",
            "Change only content and palette",
            "palette_json=",
            "Anim.beamer(deck/figs, base)",
            "\\janim",
            "python -m splinx deck build",
            "preview the animation alone",
            "slides=[{\"title\"",
            "sx.deck.add_animation(",
        ] {
            assert!(first.contains(needle), "{needle}: {first}");
        }
        assert!(text.find("## The deck is always the template") < text.find("## The animation"), "the template comes first");
        assert!(PROJECT.contains("`splinx-slides` (any deck, talk or lecture: always the lecture template"));
    }

    /// The slides skill points to the app's Deck view for reviewing a built deck.
    #[test]
    fn the_slides_skill_reviews_decks_in_the_deck_view() {
        let (_, text) = SKILLS.iter().find(|(n, _)| *n == "splinx-slides").expect("splinx-slides is bundled");
        let checklist = text.split_once("## Checklist").map(|(_, c)| c).expect("a checklist");
        assert!(checklist.contains("`deck_open`, then `deck_sheet`"), "{checklist}");
    }

    #[test]
    fn the_math_skill_points_to_the_pack_sheet() {
        let (_, text) = SKILLS.iter().find(|(n, _)| *n == "splinx-math").expect("splinx-math is bundled");
        for needle in [
            "import splinx.math as sm",
            "sm.math_theme()",
            "python_help(\"math\")",
            "find_examples(pack=\"math\")",
            "sm.LinearMap",
            "sm.MatrixPath",
            "sm.EigenProbe",
            "sm.MatVec",
            "sm.ChangeOfBasis",
            "sm.LinearSpace3D",
            "sm.Matrix(",
            "path=\"polar\"",
            "sm.MatMul",
            "sm.Determinant",
            "sm.EigenDecomposition",
            "signed=True",
            "sm.ConformalGrid",
            "sm.power_path",
            "sm.domain_color",
            "mode=\"vector\"",
            "arg 0 = sky",
            "|f| = 2^k",
            "sm.RiemannSphere",
            "stereographic from N onto the equatorial plane",
            "sm.LiftToSphere",
            "sm.MobiusFlow",
            "sm.contour_integral",
            "sm.residue",
            "sm.ContourIntegral",
            "python_help(\"math-calculus\")",
            "sm.derivative",
            "sm.Tangent",
            "sm.EpsilonDelta",
            "ed.lens(",
            "sm.TaylorSeries",
            "sm.PowerSeriesDisc",
            "sm.Accumulation",
            "sm.Darboux",
            "sm.PartialSums",
            "sm.level_sets",
            "sm.GradientFlow",
            "field=gmm, noise=1",
            "sm.surface_with_levels",
            "splinx-math-prob",
        ] {
            assert!(text.contains(needle), "{needle}");
        }
    }

    #[test]
    fn the_prob_skill_points_to_the_prob_sheets() {
        let (_, text) = SKILLS.iter().find(|(n, _)| *n == "splinx-math-prob").expect("splinx-math-prob is bundled");
        for needle in [
            "import splinx.math.prob as sp",
            "python_help(\"math-prob\")",
            "python_help(\"math-diffusion\")",
            "find_examples(\"optimal transport\", pack=\"math\")",
            "sp.GMM",
            "sp.Cloud",
            "sp.density",
            "sp.particles",
            "sp.ot_exact",
            "sp.sinkhorn",
            "sp.CouplingLines",
            "sp.McCann",
            "sp.CouplingMatrix",
            "sp.SinkhornAnneal",
            "sp.GaussianBrenier",
            "sp.QuantileView",
            "sp.beckmann",
            "sp.BeckmannFlow",
            "sp.MassPackets",
            "geometry=\"fisher_rao\"",
            "sp.Dirichlet",
            "sp.Tetrahedron",
            "sp.ProductSimplex",
            "sp.DBTMField((3, 3), a=(5, 1), sigma=0.55)",
            "sp.CoarseToFine",
            "sp.CommitmentPlot",
            "State only\n  what the paper proves",
            "sp.Schedule.vp_linear",
            "t = 0 data",
            "sp.ForwardNoising",
            "sp.ReverseSDE",
            "sp.ProbabilityFlow",
            "sp.ScoreField",
            "t = 0 noise",
            "sp.ot_pairs",
            "sp.RectifiedFlow",
            "approximate",
            "sp.FlowPaths",
            "sp.SchrodingerBridge",
            "sp.I2SBToy",
        ] {
            assert!(text.contains(needle), "{needle}");
        }
    }

    #[test]
    fn the_workspace_is_written_once_and_kept_up_to_date() {
        let tmp = splinx_testkit::temp_dir("ws");
        let dir = tmp.join("ws");
        let style = dir.join("style.json");
        let ws = dir.join(WORKSPACE);
        ensure_workspace(&ws, &style, &Machine::default()).unwrap();
        assert_eq!(std::fs::read_to_string(&style).unwrap(), DEFAULT_STYLE, "a missing style starts as the default");
        let claude = std::fs::read_to_string(ws.join("CLAUDE.md")).unwrap();
        assert!(claude.contains("#0500B5"));
        assert_eq!(std::fs::read_to_string(ws.join("AGENTS.md")).unwrap(), claude);
        for (name, _) in SKILLS {
            assert!(ws.join(".claude/skills").join(name).join("SKILL.md").is_file(), "{name}");
        }
        // A new style shows the next time.
        std::fs::write(&style, r##"{"palette": {"ink": "#112233"}}"##).unwrap();
        ensure_workspace(&ws, &style, &Machine::default()).unwrap();
        let claude = std::fs::read_to_string(ws.join("CLAUDE.md")).unwrap();
        assert!(claude.contains("`ink` #112233") && !claude.contains("#0500B5"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
