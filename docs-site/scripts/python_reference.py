"""The Python library reference: every public function and class of the `splinx` package, by block, with examples.

    python scripts/python_reference.py            # read the package, run the examples, write the pages
    python scripts/python_reference.py --check    # the same, then fail on a missing or failing example
    python scripts/python_reference.py --try MOD  # run the examples of these modules (comma separated) only
    python scripts/python_reference.py --try MOD --cells a,b  # only these examples of it; the results are stored

The blocks follow the package's packs (the README's block grid). Each module gets a page: its purpose (the module
docstring), then every public name with how it is called (`sx.circle(…)`), its signature and its documentation, and
an example. Examples are script cells in `python/examples/<module>.py`, each starting with `# %% <name>`; a cell
runs on its own with a headless engine, and the figure it writes (PDF, PNG or video) is shown under its code, with
what it prints. A function that only returns data has nothing to draw: its cell starts `# %% <name>  [no picture]`
and the page shows what it prints only. `--check` also fails on a picture that is almost all one colour or looks the
same as another on its page (scripts/picture_check.py), apart from those listed in python/pictures-known.txt.
"""
from __future__ import annotations

import argparse
import concurrent.futures as cf
import importlib
import inspect
import json
import os
import pkgutil
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

SITE = Path(__file__).resolve().parent.parent
REPO = SITE.parent
PKG = REPO / "clients" / "python"
sys.path.insert(0, str(PKG))
import splinx  # noqa: E402

PAGES = SITE / "content" / "docs" / "python"
EXAMPLES = SITE / "python" / "examples"
MEDIA = SITE / "public" / "media" / "py"
DATA = SITE / "data"
PENDING = SITE / "python" / "pending.txt"
KNOWN_PICTURES = SITE / "python" / "pictures-known.txt"
NO_PICTURE: set[str] = set()  # "module.name" of the cells marked [no picture]

# block: (title, description, module prefixes, sidebar icon)
BLOCKS = [
    ("core", "Core", "Documents, shapes, text and LaTeX, colour, layout and export: what every figure is made of.",
     ["splinx.draw", "splinx.layout", "splinx.annotate", "splinx.look", "splinx.palette", "splinx.tex", "splinx.tikzin",
      "splinx.plaintext", "splinx.params", "splinx.check", "splinx.svgin", "splinx.storage", "splinx.compute_cache",
      "splinx.scratch", "splinx.native", "splinx.headless", "splinx.help", "splinx.client", "splinx.bib",
      "splinx.spell", "splinx.variables"], "dt-pen"),
    ("animation", "Animation", "Timelines, easing, morphs, insets, narration and video export.", ["splinx.anim"], "dt-keyframe"),
    ("plots", "Plots", "Number lines, polar axes, implicit curves, fields, charts and tables.", ["splinx.plot"], "dt-chart"),
    ("geometry", "Geometry", "Regular polygons, stars, arcs, sectors, boolean operations and tangent constructions on drawings.", ["splinx.geo"], "sx-pathfinder"),
    ("math", "Math", "Calculus, linear algebra, complex functions, dynamics, number theory, meshes and manifolds.",
     ["splinx.math.calculus", "splinx.math.conformal", "splinx.math.construct", "splinx.math.contour",
      "splinx.math.curves", "splinx.math.domain", "splinx.math.dynamics", "splinx.math.factor", "splinx.math.gp",
      "splinx.math.linalg", "splinx.math.matops", "splinx.math.matrices", "splinx.math.mesh", "splinx.math.multivar",
      "splinx.math.number", "splinx.math.phase", "splinx.math.proof", "splinx.math.sampling", "splinx.math.series", "splinx.math.space3d", "splinx.math.sphere",
      "splinx.math.symmetry", "splinx.math.theme", "splinx.math.manifold", "splinx.math"], "dt-equation"),
    ("transport", "Probability and transport", "Measures, diffusion, flow matching, bridges and optimal transport.",
     ["splinx.math.prob"], "dt-atom"),
    ("three", "3D and Materials", "Live solids, materials, ray tracing, surfaces, isosurfaces and splats.", ["splinx.three"], "sx-cube"),
    ("cs", "Computer science", "Syntax-coloured code and graphs.", ["splinx.cs"], "code"),
    ("physics", "Physics", "Vector fields, stream lines and simulations.", ["splinx.physics"], "dt-mesh"),
    ("chemistry", "Chemistry", "Molecules by name or SMILES, reaction schemes, mechanisms, orbitals and surfaces.",
     ["splinx.chem"], "dt-atom"),
    ("proteins", "Protein structures", "Structures from the Protein Data Bank, cartoons, folding and trajectories.",
     ["splinx.chem.proteins", "splinx.chem.cartoon", "splinx.chem.folding", "splinx.chem.foldview",
      "splinx.chem.foldplots", "splinx.chem.foldtime", "splinx.chem.funnel", "splinx.chem.dynamics",
      "splinx.chem.mdfiles", "splinx.chem.trajectories"], "dt-atom"),
    ("diagrams", "Diagrams", "Diagrams from constraints: say what is there and how it relates, and the layout is solved.",
     ["splinx.diagram"], "dt-connector"),
    ("decks", "Decks", "Slide decks: palettes, themes, frames and the build pipeline.", ["splinx.deck"], "dt-layout"),
]
SKIP = {"splinx.__main__", "splinx._watchdog"}

# The opening of each block's overview page: what the block is for and how it fits with the rest.
BLOCK_INTROS = {
    "core": "Every figure starts here: a document, shapes, text and LaTeX labels, colours and layout, written out as PDF, SVG or images. The rest of the package builds on these calls, and the same calls work headless or against the running app.",
    "animation": "Figures that move. A timeline plays animations one after another or together, with easing; shapes and equations morph into one another; insets, lifts into 3D and draft narration help an explainer tell its story. Scenes export as video, GIF or frames.",
    "plots": "Plots beyond the basic axes of the core: number lines, polar and implicit plots, fields drawn as bands and arrows, chart helpers and tables. They share the core's look, so a plot sits naturally beside the rest of a figure.",
    "geometry": "Regular polygons, stars, arcs, sectors and rings, boolean operations (union, intersection, difference) on any drawing, and tangent constructions (circles touching three shapes, common tangents, crossings, trimming). Useful wherever a figure needs exact geometric shapes rather than freehand ones.",
    "math": "Mathematics drawn the way it is taught: calculus with tangents and areas, linear maps bending a grid, complex functions by domain colouring, dynamics and fractals, number theory, curves, meshes and differential forms on manifolds. The pack uses a dark lecture palette by default and animates where motion explains.",
    "transport": "Probability and optimal transport: measures and their densities, stochastic differential equations, diffusion and flow-matching models with exact marginals, bridges between distributions, and transport plans on point clouds, graphs and simplices.",
    "three": "Three-dimensional figures: live solids made by extruding, revolving and inflating shapes, combined with booleans and given materials; ray-traced renders; parametric surfaces with hidden lines; isosurfaces of sampled fields; and Gaussian splats.",
    "cs": "Computer science figures: source code typeset with syntax colours, and graphs with their vertices laid out automatically.",
    "physics": "Vector fields and the motion they cause: arrows and stream lines of a field, flows running along them, and small simulations of particles, gases and cloth for explainers.",
    "chemistry": "Molecules from a bundled library or by SMILES, drawn flat as in reaction schemes or in 3D as ball-and-stick and space-filling models; reactions with curly-arrow mechanisms; orbitals and molecular surfaces; and animations of reactions and of structures unfolding.",
    "proteins": "Protein structures from PDB files drawn as cartoons, folding simulated with a structure-based model and shown as it happens, with the analysis plots that go with it, and molecular-dynamics trajectories read and written in common formats.",
    "diagrams": "Diagrams described by what they contain and how the parts relate (this circle inside that one, these labels apart), with the layout found by optimisation. Shapes, constraints and objectives can also be written in a small declarative language.",
    "decks": "Slide decks for talks and lectures: colour palettes derived from a brand or a logo, a LaTeX theme, frames for figures and animations, and a build that produces the PDF, the handout and a web deck.",
}


def block_of(mod: str) -> str | None:
    best, n = None, -1
    for key, _, _, prefixes, _ in BLOCKS:
        for p in prefixes:
            if (mod == p or mod.startswith(p + ".")) and len(p) > n:
                best, n = key, len(p)
    return best


def modules() -> dict[str, object]:
    """Every module of the package, once (aliases that are the same module object counted once)."""
    seen, out = set(), {}

    def walk(pkg, prefix):
        for m in pkgutil.iter_modules(pkg.__path__):
            name = prefix + m.name
            if m.name.startswith("_") or name in SKIP:
                continue
            try:
                mod = importlib.import_module(name)
            except Exception as e:  # noqa: BLE001
                print(f"  cannot import {name}: {e}")
                continue
            if id(mod) not in seen:
                seen.add(id(mod))
                out[mod.__name__] = mod
            if m.ispkg:
                walk(mod, name + ".")
    walk(splinx, "splinx.")
    return out


def public(mod) -> list[tuple[str, object]]:
    names = getattr(mod, "__all__", None) or [n for n in vars(mod) if not n.startswith("_")]
    out = []
    for n in names:
        o = getattr(mod, n, None)
        if (inspect.isfunction(o) or inspect.isclass(o)) and getattr(o, "__module__", None) == mod.__name__:
            out.append((n, o))
    return out


ALIASES = [("splinx.math.prob", "sp", "import splinx.math.prob as sp"),
           ("splinx.math.manifold", "mf", "import splinx.math.manifold as mf"),
           ("splinx.math", "sm", "import splinx.math as sm")]


def call_name(mod: str, name: str, obj) -> str:
    """How a reader calls it: `sx.circle` when the drawing namespace has it, else the pack's alias or full path."""
    from splinx import draw as sx
    try:
        if getattr(sx, name, None) is obj:
            return f"sx.{name}"
    except Exception:  # noqa: BLE001
        pass
    for prefix, alias, _ in ALIASES:
        if mod == prefix or mod.startswith(prefix + "."):
            pkg = importlib.import_module(prefix)
            if getattr(pkg, name, None) is obj:
                return f"{alias}.{name}"
    return f"{mod}.{name}"


def signature(obj) -> str:
    """`obj`'s signature as valid Python (the page's signature block must parse): a default without a literal (a
    dataclass field's factory, a sentinel object) shows as `...`."""
    try:
        s = str(inspect.signature(obj))
    except (TypeError, ValueError):
        return "(...)"
    s = s.replace("<factory>", "...")
    s = re.sub(r"(=\s*)<[^<>]*? at 0x[0-9a-f]+>", r"\1...", s)
    s = re.sub(r"<([^>]+?) at 0x[0-9a-f]+>", r"\1", s)
    # postponed annotations print as strings: show them as written
    return re.sub(r"(: |-> )'([^']*)'", r"\1\2", s)


ROLE = re.compile(r":(?:func|class|data|meth|attr|mod):`~?([^`]+)`")
MODROLE = re.compile(r":mod:`~?([^`]+)`")


MATH = re.compile(r"(\$\$.+?\$\$|\$[^$\n]+?\$)", re.S)


def prose_md(text: str) -> str:
    """Prose as MDX: code spans first (a dollar in code is a dollar), then maths ($…$, $$…$$) kept for KaTeX, the
    rest through `_prose_md`."""
    text = MODROLE.sub(lambda m: f"``{m.group(1)}``", text)
    text = ROLE.sub(lambda m: f"``{m.group(1).split('.')[-1]}``", text)
    out = []
    for i, part in enumerate(re.split(r"(``.+?``|`[^`\n]+?`)", text, flags=re.S)):
        if i % 2:
            out.append("`" + part.strip("`") + "`")
        else:
            pieces = MATH.split(part)
            # display maths on lines of its own, so it is typeset as a display (centred, full size)
            show = lambda q: "\n\n$$\n" + q[2:-2].strip() + "\n$$\n\n" if q.startswith("$$") else q  # noqa: E731
            out.append("".join(show(q) if j % 2 else _prose_md(q) for j, q in enumerate(pieces)))
    return "".join(out)


def _prose_md(text: str) -> str:
    """Prose as MDX: reST roles and double backticks to inline code, braces and angle brackets escaped outside it."""
    text = MODROLE.sub(lambda m: f"`{m.group(1)}`", text)
    text = ROLE.sub(lambda m: f"`{m.group(1).split('.')[-1]}`", text).replace("``", "`")
    parts = text.split("`")
    if len(parts) % 2 == 0:  # an unclosed backtick: show it as an apostrophe
        parts = text.replace("`", "'").split("`")
    for i in range(0, len(parts), 2):
        parts[i] = parts[i].replace("{", "\\{").replace("}", "\\}").replace("<", "&lt;").replace(">", "&gt;")
    return "`".join(parts)


def parses(code: str) -> bool:
    """Is `code` valid Python? A docstring's cheat sheet in pseudo-code (calls run together on one line, `…` for
    arguments) is shown as text, so every Python block on a page parses."""
    try:
        compile(code, "<doc>", "exec")
    except (SyntaxError, ValueError):
        return False
    return True


def doc_md(doc: str) -> str:
    """A docstring as MDX: indented blocks become code blocks (shell for command lines, else Python), a paragraph
    ending in `::` introduces one with a colon, and the prose keeps its paragraphs and lists."""
    lines = doc.splitlines()
    indent = lambda l: len(l) - len(l.lstrip(" "))  # noqa: E731
    out, prose, i = [], [], 0

    def flush():
        if prose:
            out.append(prose_md("\n".join(prose)))
            prose.clear()

    while i < len(lines):
        line = lines[i]
        if line.strip() and indent(line) >= 4 and not (prose and prose[-1].lstrip().startswith(("- ", "* ")) and indent(line) <= 6):
            block = []
            while i < len(lines) and (indent(lines[i]) >= 4 or (not lines[i].strip() and i + 1 < len(lines) and indent(lines[i + 1]) >= 4)):
                block.append(lines[i])
                i += 1
            if prose and prose[-1].rstrip().endswith("::"):
                prose[-1] = prose[-1].rstrip()[:-1]
            flush()
            cut = min(indent(l) for l in block if l.strip())
            code = "\n".join(l[cut:] for l in block).strip("\n")
            shell = all(l.lstrip().startswith(("python -m", "$ ", "splinx", "cargo ", "pip ", "npm ")) for l in code.splitlines() if l.strip())
            out.append(f"```{'sh' if shell else 'python' if parses(code) else 'text'}\n" + code + "\n```")
            continue
        if not line.strip():
            flush()
            out.append("")
        else:
            prose.append(line)
        i += 1
    flush()
    text = "\n".join(out)
    return re.sub(r"\n{3,}", "\n\n", text).strip()


def safe(name: str) -> str:
    """A name for files and anchors that stays distinct on case-insensitive disks: `Union` → `union-c`, `union`
    stays `union`."""
    return name.lower() + ("-c" if any(c.isupper() for c in name) else "")


def slug(mod: str) -> str:
    return mod.removeprefix("splinx.").replace(".", "-")


def title(mod) -> str:
    last = mod.__name__.split(".")[-1]
    return {"draw": "Drawing", "gp": "Geometry processing", "ot": "Optimal transport", "sde": "Stochastic equations",
            "ad": "Automatic differentiation", "linalg": "Linear algebra", "cs": "Computer science",
            "md": "Molecular dynamics", "mdfiles": "Trajectory files", "foldview": "Folding views",
            "foldplots": "Folding plots", "foldtime": "Folding time", "otviz": "Transport plans",
            "dbtm": "Beckmann transport", "catdiff": "Categorical diffusion", "flowmatch": "Flow matching",
            "matops": "Matrix operations", "multivar": "Several variables", "space3d": "Linear maps of space",
            "react3d": "Reactions in 3D", "iso": "Isosurfaces", "axes3d": "3D axes", "live": "Live solids",
            "webcache": "Web cache", "webstyle": "Web style", "theme_use": "Using a theme",
            "compute_cache": "Compute cache", "svgin": "SVG input", "plaintext": "Plain text", "tex": "LaTeX",
            }.get(last, last.replace("_", " ").capitalize())


def plain_math(s: str) -> str:
    """$\\rho_i$ → ρ_i style text, for places without KaTeX (page descriptions)."""
    def one(m):
        t = m.group(0).strip("$")
        for a, b in (("\\le", "≤"), ("\\ge", "≥"), ("\\to", "→"), ("\\cdot", "·"), ("\\infty", "∞"), ("\\in", "∈")):
            t = t.replace(a, b)
        t = re.sub(r"\\([a-zA-Z]+)", lambda g: GREEK.get(g.group(1), g.group(1)), t)
        return t.replace("{", "").replace("}", "")
    return MATH.sub(one, s)


GREEK = {k: v for k, v in zip(
    "alpha beta gamma delta epsilon zeta eta theta iota kappa lambda mu nu xi pi rho sigma tau phi chi psi omega Gamma Delta Theta Lambda Xi Pi Sigma Phi Psi Omega".split(),
    "α β γ δ ε ζ η θ ι κ λ μ ν ξ π ρ σ τ φ χ ψ ω Γ Δ Θ Λ Ξ Π Σ Φ Ψ Ω".split())}


def first_sentence(doc: str) -> str:
    doc = plain_math(" ".join((doc or "").strip().split()))
    m = re.match(r"(.+?[.:])(\s|$)", doc)
    s = (m.group(1) if m else doc)[:200].rstrip(":")
    return ROLE.sub(lambda m: m.group(1).split(".")[-1], s).replace("``", "")


# ------------------------------------------------------------------ examples
def load_cells() -> dict[str, dict[str, str]]:
    """{module: {name: code}} from python/examples/<slug>.py (`# %% name` starts a cell)."""
    out = {}
    for f in sorted(EXAMPLES.glob("*.py")):
        mod = "splinx." + f.stem.replace("-", ".")
        cells, cur, buf = {}, None, []
        for line in f.read_text().splitlines():
            m = re.match(r"# %% (\S+)\s*(\[no picture\])?\s*$", line)
            if m:
                if cur:
                    cells[cur] = "\n".join(buf).strip() + "\n"
                cur, buf = m.group(1), []
                if m.group(2):
                    NO_PICTURE.add(f"{mod}.{cur}")
            elif cur:
                buf.append(line)
        if cur:
            cells[cur] = "\n".join(buf).strip() + "\n"
        out[mod] = cells
    return out


PRELUDE = """import os as _os, contextlib as _cl, splinx.draw as _sx, splinx.check as _ck
_sx.OUT = _os.environ["SX_EXAMPLE_OUT"]
_doc = _sx.doc
@_cl.contextmanager
def _checked(*a, **k):
    with _doc(*a, **k) as d:
        yield d
        for _m in _ck.report(lines=True):
            if _m.split(":")[0] in ("overlap", "off-canvas", "crossed", "covered"):
                print("SXCHECK", _m, flush=True)
_sx.doc = _checked
"""


def run_cell(code: str, timeout: int = 600, files: tuple = ()) -> dict:
    """Run one example cell in a fresh folder; `files` are linked into it so the cell can open them by name."""
    out = Path(tempfile.mkdtemp(prefix="sx-pyex-"))
    for f in files:
        (out / Path(f).name).symlink_to(Path(f).resolve())
    env = dict(os.environ, SX_EXAMPLE_OUT=str(out), PYTHONPATH=str(PKG), MPLBACKEND="Agg")
    env.setdefault("SPLINX_SUPPORT_DIR", tempfile.mkdtemp(prefix="sx-docs-support-"))
    try:
        p = subprocess.run([sys.executable, "-c", PRELUDE + code], cwd=out, env=env, capture_output=True, text=True,
                           timeout=timeout)
    except subprocess.TimeoutExpired:
        return {"ok": False, "error": f"timed out after {timeout} s"}
    if p.returncode != 0:
        err = (p.stderr or p.stdout).strip().splitlines()
        return {"ok": False, "error": " | ".join(err[-3:])[:500]}
    files = sorted((f for f in out.rglob("*") if f.is_file()), key=lambda f: f.stat().st_mtime)
    pick = lambda exts: next((f for f in reversed(files) if f.suffix.lower() in exts), None)  # noqa: E731
    # a cell whose flagged layout was looked at and is right says why: "# lint-ok: <reason>"
    issues = [] if "# lint-ok:" in code else [l[8:] for l in p.stdout.splitlines() if l.startswith("SXCHECK ")]
    return {"ok": True, "issues": issues, "video": pick({".mp4"}), "pdf": pick({".pdf"}), "image": pick({".png", ".webp", ".jpg"}),
            "stdout": printed(p.stdout, out), "dir": out}


def printed(stdout: str, folder: Path) -> str:
    """What a cell prints, as the page shows it: without the layout check's lines, its scratch folder as `.`."""
    lines = [l.rstrip() for l in stdout.splitlines() if not l.startswith("SXCHECK ")]
    text = "\n".join(lines).strip().replace(str(folder), ".").replace(str(folder.resolve()), ".")
    return text if len(text) <= 600 else text[:600] + " …"


def picture_pages(results: dict) -> dict[str, list]:
    """{module: [(name, picture file)]} of the stored results that show a picture."""
    pages: dict[str, list] = {}
    for k, v in sorted(results.items()):
        if v.get("ok") and v.get("media") == "shot":
            m, n = k.rsplit(".", 1)
            pages.setdefault(m, []).append((k, MEDIA / f"{slug(m)}-{safe(n)}.webp"))
    return pages


def to_webp(src: Path, dest: Path):
    from PIL import Image, ImageChops
    if src.suffix.lower() == ".pdf":
        png = src.with_suffix(".render")
        subprocess.run(["pdftoppm", "-r", "288", "-png", "-singlefile", "-f", "1", "-l", "1", str(src), str(png)], check=True)
        src = png.with_suffix(".render.png")
    im = Image.open(src).convert("RGB")
    # sharp when a reader enlarges it (click to view large): up to 2600 px on the long side
    if max(im.size) > 2600:
        im.thumbnail((2600, 2600))
    box = ImageChops.difference(im, Image.new("RGB", im.size, (255, 255, 255))).getbbox()
    if box:
        m = max(18, round(0.012 * max(im.size)))
        im = im.crop((max(0, box[0] - m), max(0, box[1] - m), min(im.width, box[2] + m), min(im.height, box[3] + m)))
    dest.parent.mkdir(parents=True, exist_ok=True)
    im.save(dest, "WEBP", quality=86, method=6)


# ------------------------------------------------------------------ pages
def page(mod, items, cells, results) -> str:
    md = slug(mod.__name__)
    doc = inspect.getdoc(mod) or ""
    lines = [f"---\ntitle: {json.dumps(title(mod))}\ndescription: {json.dumps(first_sentence(doc) or mod.__name__)}\n---\n",
             "{/* generated by scripts/python_reference.py from the package: do not edit */}\n",
             f"Module `{mod.__name__}`\n"]
    # the module's text without its first sentence (that is the page's description)
    head, _, tail = doc.partition("\n\n")
    m = re.match(r"(.+?[.:])(\s|$)", head, re.S)
    head_rest = head[m.end():].strip() if m else ""
    # an opening that goes on after its first sentence is shown whole, as the page's lead
    rest = (head + "\n\n" + tail) if head_rest else tail
    if rest.strip():
        lines.append(doc_md(rest.strip("\n")) + "\n")
    for name, obj in sorted(items, key=lambda x: (not inspect.isclass(x[1]), x[0].lower())):
        call = call_name(mod.__name__, name, obj)
        kind = "class" if inspect.isclass(obj) else ""
        lines.append(f"### {name} [#{safe(name)}]\n")
        d = inspect.getdoc(obj) or ""
        lead, _, more = d.partition("\n\n")
        if lead.strip():
            lines.append(doc_md(lead) + "\n")
        lines.append("```python\n" + (f"{kind} " if kind else "") + call + signature(obj) + "\n```\n")
        if more.strip():
            lines.append(doc_md(more) + "\n")
        code, res = cells.get(name), results.get(f"{mod.__name__}.{name}")
        if code and res and res.get("ok"):
            lines.append(f"<Example title={json.dumps(res.get('title') or name)}>\n")
            lines.append("```python\n" + code.rstrip() + "\n```\n")
            if res.get("media") == "shot":
                lines.append(f'<Shot name="py/{md}-{safe(name)}" small alt={json.dumps("The figure the example draws with " + name)} />\n')
            elif res.get("media") == "clip":
                lines.append(f'<Clip name="py/{md}-{safe(name)}" />\n')
            if res.get("prints"):
                lines.append("Prints:\n\n```text\n" + res["prints"] + "\n```\n")
            lines.append("</Example>\n")
    return "\n".join(lines)


def overview(key, ttl, desc, mods) -> str:
    intro = BLOCK_INTROS.get(key, "")
    cards = "\n".join(f'  <Card title={json.dumps(title(m))} href="/docs/python/{key}/{slug(m.__name__)}">{json.dumps(first_sentence(inspect.getdoc(m) or ""))[1:-1]}</Card>' for m in mods)
    return (f"---\ntitle: {json.dumps(ttl)}\ndescription: {json.dumps(desc)}\n---\n\n"
            "{/* generated by scripts/python_reference.py: replace with a hand-written overview by removing this line */}\n\n"
            f'{intro}\n\n<Clip name="python-{key}" />\n\n## Modules\n\nEach module has its own page: what it is for, every function and class with its signature and documentation, and an example with the figure it draws.\n\n<Cards>\n{cards}\n</Cards>\n')


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--check", action="store_true")
    ap.add_argument("--try", dest="try_", help="run the examples of these modules (slugs or names, comma separated)")
    ap.add_argument("--cells", help="with --try: only these examples of the modules (names, comma separated)")
    ap.add_argument("--jobs", type=int, default=4)
    ap.add_argument("--pages", action="store_true", help="write the pages from the stored example results, running nothing")
    ap.add_argument("--lint", action="store_true", help="with --try or alone: run the cells and list layout clashes only")
    a = ap.parse_args()
    os.environ.setdefault("SPLINX_CLI", str(REPO / "target" / "release" / "splinx-cli"))
    mods = modules()
    by_block: dict[str, list] = {b[0]: [] for b in BLOCKS}
    api = {}
    for name, mod in sorted(mods.items()):
        items = public(mod)
        b = block_of(name)
        if b is None:
            print(f"  {name} is in no block: add its prefix to BLOCKS")
            continue
        if not items and not (inspect.getdoc(mod) or "").strip():
            continue
        if items:
            by_block[b].append(mod)
            api[name] = items
    cells = load_cells()

    jobs = [] if a.pages else [(m, n, c) for m, cs in cells.items() for n, c in cs.items()]
    if a.try_:
        want = {("splinx." + x.replace("-", ".")) if not x.startswith("splinx.") else x for x in a.try_.split(",")}
        jobs = [j for j in jobs if j[0] in want]
        if a.cells:
            jobs = [j for j in jobs if j[1] in a.cells.split(",")]
    old = json.loads((DATA / "python-examples.json").read_text()) if (DATA / "python-examples.json").exists() else {}
    results = {} if a.try_ else dict(old)
    if a.lint:
        n = 0
        with cf.ThreadPoolExecutor(a.jobs) as ex:
            futs = {ex.submit(run_cell, c): (m, nm) for m, nm, c in jobs}
            for f in cf.as_completed(futs):
                m, nm = futs[f]
                r = f.result()
                shutil.rmtree(r.get("dir", ""), ignore_errors=True) if r.get("dir") else None
                for msg in r.get("issues", []) if r["ok"] else [f"FAIL {r['error']}"]:
                    print(f"{m}.{nm}: {msg}", flush=True)
                    n += 1
        print(f"{n} issues in {len(jobs)} cells")
        sys.exit(0)
    clips = []  # the clips written, whose sound media_audio records
    with cf.ThreadPoolExecutor(a.jobs) as ex:
        futs = {ex.submit(run_cell, c): (m, n, c) for m, n, c in jobs}
        for f in cf.as_completed(futs):
            m, n, c = futs[f]
            r = f.result()
            key = f"{m}.{n}"
            if not r["ok"]:
                results[key] = {"ok": False, "error": r["error"]}
                print(f"  FAIL {key}: {r['error']}")
                continue
            media = None
            dest = MEDIA / f"{slug(m)}-{safe(n)}"
            if a.try_ and os.environ.get("SX_TRY_PICTURES"):
                dest = Path(os.environ["SX_TRY_PICTURES"]) / f"{slug(m)}-{safe(n)}"
            if r["video"]:
                dest.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy(r["video"], dest.with_suffix(".mp4"))
                media = "clip"
                if dest.parent == MEDIA:
                    clips.append(dest.with_suffix(".mp4"))
            elif key in NO_PICTURE:
                dest.with_suffix(".webp").unlink(missing_ok=True)  # data only: what it prints is the result
            elif r["pdf"] or r["image"]:
                to_webp(r["pdf"] or r["image"], dest.with_suffix(".webp"))
                media = "shot"
            shutil.rmtree(r["dir"], ignore_errors=True)
            results[key] = {"ok": True, "media": media}
            if r["stdout"]:
                results[key]["prints"] = r["stdout"]
            if r["issues"]:
                results[key]["issues"] = r["issues"]
            if a.try_:
                print(f"  ok   {key}  media={media}")
    if clips:
        import media_audio

        media_audio.main(clips)
    if a.try_:
        bad = [k for k, v in results.items() if not v["ok"]]
        names = {f"{m}.{n}" for m in {j[0] for j in jobs} for n, _ in api.get(m, [])}
        missing = sorted(k for k in names if k not in {f"{m}.{n}" for m, cs in cells.items() for n in cs})
        print(f"{len(results) - len(bad)} ok, {len(bad)} failing; without an example: {', '.join(missing) or 'none'}")
        if not bad and not os.environ.get("SX_TRY_PICTURES"):
            # the tried modules' results replace their stored ones, so `--pages` writes them
            kept = {k: v for k, v in old.items() if k not in results}
            (DATA / "python-examples.json").write_text(json.dumps({**kept, **results}, indent=1, sort_keys=True) + "\n")
        sys.exit(1 if bad else 0)
    results = {k: v for k, v in results.items() if k.rsplit(".", 1)[0] in cells and k.rsplit(".", 1)[1] in cells[k.rsplit(".", 1)[0]]}
    DATA.mkdir(exist_ok=True)
    (DATA / "python-examples.json").write_text(json.dumps(results, indent=1, sort_keys=True) + "\n")

    written = {}
    root_pages = []
    for key, ttl, desc, _, icon in BLOCKS:
        ms = by_block[key]
        if not ms:
            continue
        root_pages.append(key)
        written[f"{key}/meta.json"] = json.dumps({"title": ttl, "icon": icon, "pages": [slug(m.__name__) for m in ms]}, indent=2) + "\n"
        written[f"{key}/index.mdx"] = overview(key, ttl, desc, ms)
        for m in ms:
            written[f"{key}/{slug(m.__name__)}.mdx"] = page(m, api[m.__name__], cells.get(m.__name__, {}), results)
    written["meta.json"] = json.dumps({"title": "Python", "icon": "code", "root": True,
                                       "description": "The splinx package, block by block.",
                                       "pages": ["index", "---Blocks---", *root_pages]}, indent=2) + "\n"
    for rel, text in written.items():
        f = PAGES / rel
        f.parent.mkdir(parents=True, exist_ok=True)
        if f.exists() and "generated by scripts/python_reference.py" not in f.read_text() and rel.endswith(".mdx"):
            continue  # a hand-written page stays
        if not f.exists() or f.read_text() != text:
            f.write_text(text)
    total = sum(len(v) for v in api.values())
    have = {f"{m}.{n}" for m, cs in cells.items() for n in cs}
    covered = sum(1 for m, its in api.items() for n, _ in its if results.get(f"{m}.{n}", {}).get("ok"))
    pending = {l.strip() for l in PENDING.read_text().splitlines() if l.strip() and not l.startswith("#")} if PENDING.exists() else set()
    missing = sorted(f"{m}.{n}" for m, its in api.items() for n, _ in its if f"{m}.{n}" not in have and f"{m}.{n}" not in pending)
    failing = sorted(k for k, v in results.items() if not v["ok"])
    clashing = sorted(k for k, v in results.items() if v.get("issues"))
    print(f"{covered}/{total} public names have a working example; {len(failing)} failing; {len(missing)} missing beyond pending.txt")
    print(f"{len(clashing)} examples with layout clashes")
    poor = []
    if a.check:
        from picture_check import known, problems
        poor = [p for p in problems(picture_pages(results)) if p.split(" ", 2)[1] not in known(KNOWN_PICTURES)]
        print(f"{len(poor)} pictures blank or the same as another on their page")
        for p in poor:
            print("  PICTURE", p)
    if a.check and (failing or missing or clashing or poor):
        for k in failing:
            print("  FAIL", k, results[k]["error"])
        for k in clashing:
            print("  CLASH", k, "; ".join(results[k]["issues"]))
        for k in missing:
            print("  MISSING", k)
        sys.exit(1)


if __name__ == "__main__":
    main()
