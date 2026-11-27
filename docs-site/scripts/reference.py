"""The command reference: exported from Splinx, its examples run, its pages written, its coverage checked.

    python scripts/reference.py            # export, run every example, write the pages
    python scripts/reference.py --check    # the same, then fail on a command without an example (beyond
                                           # reference/pending.txt), a failing example or stale pages, or a
                                           # picture that is blank or the same as another on its page (beyond
                                           # reference/pictures-known.txt; see scripts/picture_check.py)

Inputs: the engine's commands (`engine.commands` of a headless `splinx-cli`), the app's menus, tools and own
commands (`data/app.json`, from the ignored test `export_for_docs` in crates/ui-egui), and the examples in
`reference/examples/*.py`. An example is data: a starting fixture and the calls to make, so the same example runs
here and is shown on the page as Python. Outputs: `data/commands.json`, `data/examples.json`, pictures in
`public/media/ref/`, and one page per area in `content/docs/reference/commands/`.
"""
from __future__ import annotations

import argparse
import base64
import hashlib
import importlib.util
import io
import json
import keyword
import os
import re
import sys
from pathlib import Path

SITE = Path(__file__).resolve().parent.parent
REPO = SITE.parent
sys.path.insert(0, str(REPO / "clients" / "python"))
from splinx import Session  # noqa: E402

DATA = SITE / "data"
MEDIA = SITE / "public" / "media" / "ref"
PAGES = SITE / "content" / "docs" / "reference" / "commands"
EXAMPLES = SITE / "reference" / "examples"
PENDING = SITE / "reference" / "pending.txt"
KNOWN_PICTURES = SITE / "reference" / "pictures-known.txt"

# ---------------------------------------------------------------- areas: how the reference is grouped
GROUPS = [
    ("Documents and files", ["file", "tikz", "document", "artboard", "print", "pdf", "links", "assets", "webExport", "svg", "css",
                             "clipboard", "prefs", "plugin", "command", "template"]),
    ("Selecting and editing", ["select", "edit", "magicWand", "view", "guide", "tool"]),
    ("Shapes and paths", ["shape", "path", "brush", "livePaint", "shapeBuilder", "connector", "node", "eyedropper"]),
    ("Objects and layers", ["object", "layer", "symbol", "attributes", "slice", "image", "imageTrace", "transparency",
                            "flattener"]),
    ("Colour and appearance", ["paint", "swatch", "color", "colorTheme", "recolor", "gradient", "pattern", "stroke",
                               "appearance", "effect", "svgFilter", "graphicStyle"]),
    ("Text and equations", ["text", "type", "charStyle", "paraStyle", "equation", "bib", "spell"]),
    ("Figures", ["insert", "graph", "diagram", "variables", "math"]),
    ("3D and animation", ["threeD", "perspective", "splats", "anim", "camera"]),
    ("Narration and sound", ["narration"]),
]
AREA_TITLES = {
    "math": "Mathematics",
    "file": "File", "tikz": "TikZ", "document": "Document", "artboard": "Artboards", "print": "Print", "pdf": "PDF", "links": "Links",
    "assets": "Asset export", "webExport": "Web export", "svg": "SVG interactivity", "css": "CSS", "clipboard": "Clipboard", "prefs": "Preferences",
    "plugin": "Plugins", "command": "Commands", "template": "Templates", "select": "Select", "edit": "Edit",
    "magicWand": "Magic wand", "view": "View", "guide": "Guides", "tool": "Tools", "shape": "Shapes", "path": "Paths",
    "brush": "Brushes", "livePaint": "Live paint", "shapeBuilder": "Shape builder", "connector": "Connectors",
    "node": "Nodes", "eyedropper": "Eyedropper", "object": "Objects", "layer": "Layers", "symbol": "Symbols",
    "attributes": "Attributes", "slice": "Slices", "image": "Images", "imageTrace": "Image trace",
    "transparency": "Transparency", "flattener": "Flattener", "paint": "Paint", "swatch": "Swatches", "color": "Colour",
    "colorTheme": "Colour themes", "recolor": "Recolour", "gradient": "Gradients", "pattern": "Patterns",
    "stroke": "Stroke", "appearance": "Appearance", "effect": "Effects", "svgFilter": "SVG filters", "graphicStyle": "Graphic styles",
    "text": "Text", "type": "Type", "charStyle": "Character styles", "paraStyle": "Paragraph styles",
    "equation": "Equations", "bib": "Bibliography", "spell": "Spelling", "insert": "Insert", "graph": "Graphs", "diagram": "Diagrams", "variables": "Variables", "threeD": "3D",
    "perspective": "Perspective", "splats": "Splats", "anim": "Animation", "camera": "Camera", "narration": "Narration",
}

# ---------------------------------------------------------------- fixtures: where an example starts
# Each is a list of (variable or None, command, params). Variables hold the new object's id.
FIXTURES: dict[str, list[tuple[str | None, str, dict]]] = {
    "none": [],
    "blank": [(None, "file.new", {"width": 320, "height": 200})],
    "shapes": [
        (None, "file.new", {"width": 320, "height": 200}),
        ("rect", "shape.rectangle", {"x": 40, "y": 50, "width": 100, "height": 70}),
        (None, "paint.setFill", {"color": "#3B5BDB"}),
        ("circle", "shape.ellipse", {"x": 180, "y": 50, "width": 80, "height": 80}),
        (None, "paint.setFill", {"color": "#1EAAF3"}),
        (None, "select.set", {"ids": []}),
    ],
    "text": [
        (None, "file.new", {"width": 320, "height": 200}),
        ("label", "text.create", {"x": 40, "y": 100, "text": "Results"}),
        (None, "select.set", {"ids": []}),
    ],
}
FIXTURE_NOTES = {"blank": "a new 320 × 200 pt document", "shapes": "a document with a blue rectangle and a sky circle",
                 "text": "a document with the label “Results”"}


def resolve(v, env):
    """`"$rect"` → the id the fixture or an earlier call stored; lists and dicts resolved inside."""
    if isinstance(v, str) and v.startswith("$") and v[1:] in env:
        return env[v[1:]]
    if isinstance(v, list):
        return [resolve(x, env) for x in v]
    if isinstance(v, dict):
        return {k: resolve(x, env) for k, x in v.items()}
    return v


def kwarg(k: str) -> bool:
    """A name that can be a keyword argument (`from`, `in`, `global` are Python keywords: those go in `**{...}`)."""
    return k.isidentifier() and not keyword.iskeyword(k)


def arg_src(k: str, v) -> str:
    return f"{k}={py(v)}" if kwarg(k) else f"**{{{json.dumps(k)}: {py(v)}}}"


def py(v) -> str:
    """A value as Python source, `$name` as the variable (a string such as `"$E = mc^2$"` stays a string)."""
    if isinstance(v, str) and re.fullmatch(r"\$[A-Za-z_]\w*", v):
        return v[1:]
    if isinstance(v, bool) or v is None:
        return repr(v)
    if isinstance(v, (int, float)):
        return repr(v)
    if isinstance(v, str):
        return json.dumps(v, ensure_ascii=False)
    if isinstance(v, list):
        return "[" + ", ".join(py(x) for x in v) + "]"
    if isinstance(v, dict):
        if all(kwarg(k) for k in v):
            return "dict(" + ", ".join(f"{k}={py(x)}" for k, x in v.items()) + ")"
        return "{" + ", ".join(f"{json.dumps(k)}: {py(x)}" for k, x in v.items()) + "}"
    return repr(v)


def var_key(var: str) -> tuple[str, str]:
    """`"saved:path"` keeps the result's `path` in `saved`; a bare name keeps its `id`."""
    name, _, key = var.partition(":")
    return name, key or "id"


def call_src(var, cmd, params) -> str:
    if "command" in params:  # clashes with s.ex's own first argument: the raw call
        line = f's.call("engine.execute", {{"command": {json.dumps(cmd)}, "params": {py(params)}}})'
        if var:
            name, key = var_key(var)
            line = f'{name} = {line}[{json.dumps(key)}]'
        return line
    args = ", ".join([json.dumps(cmd)] + [arg_src(k, x) for k, x in params.items()])
    line = f's.ex({args})'
    if len(line) + (len(var) + 10 if var else 0) > 92:
        parts = [json.dumps(cmd)] + [arg_src(k, x) for k, x in params.items()]
        line = "s.ex(\n    " + ",\n    ".join(parts) + ",\n)"
    if var:
        name, key = var_key(var)
        line = f'{name} = {line}[{json.dumps(key)}]'
    return line


def code_for(ex) -> str:
    lines = ["from splinx import Session", "", "s = Session()"]
    fx = FIXTURES[ex.get("fixture", "blank")]
    if fx:
        note = FIXTURE_NOTES.get(ex.get("fixture", "blank"))
        if note:
            lines.append(f"# {note}")
        lines += [call_src(v, c, p) for v, c, p in fx]
        lines.append("")
    for step in ex["calls"]:
        var, cmd, params = (step if len(step) == 3 else (None, *step))
        lines.append(call_src(var, cmd, params))
    src = "\n".join(lines)
    compile(src, ex.get("title", "example"), "exec")  # a page never shows Python that doesn't parse
    return src


def load_examples() -> dict[str, dict]:
    out = {}
    for f in sorted(EXAMPLES.glob("*.py")):
        spec = importlib.util.spec_from_file_location(f"ex_{f.stem}", f)
        mod = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(mod)
        for k, v in getattr(mod, "FIXTURES", {}).items():
            if k in FIXTURES:
                raise SystemExit(f"{f.name}: fixture {k} exists already (name file fixtures after their area: '{f.stem}-…')")
            FIXTURES[k] = v
            if getattr(mod, "FIXTURE_NOTES", {}).get(k):
                FIXTURE_NOTES[k] = mod.FIXTURE_NOTES[k]
        for k, v in mod.EXAMPLES.items():
            if k in out:
                raise SystemExit(f"{f.name}: {k} has an example already")
            out[k] = v
    return out


VOLATILE = re.compile(r"(date|time|modified|created|bytes)$", re.I)
# timings: "ms", "elapsedMs" (case-sensitive, so "items" isn't one)
TIMING = re.compile(r"ms|.*[a-z]Ms")


def stable(v, key=""):
    """A result as the page shows it: the same on every run (times, sizes of files that embed a date, generated
    keys and float noise from parallel sums left out or rounded)."""
    if (VOLATILE.search(key) or TIMING.fullmatch(key)) and v is not None:
        return "…"
    if isinstance(v, dict):
        return {k: stable(x, k) for k, x in v.items()}
    if isinstance(v, list):
        return [stable(x, key) for x in v]
    if isinstance(v, float):
        return round(v, 4)
    if isinstance(v, str) and re.fullmatch(r"img[0-9a-f]{16}", v):
        return "img…"
    return v


def clashes(doc: dict, tol: float = 0.5) -> list[str]:
    """Layout clashes in an inspected document: labels overlapping, a label partly over a filled shape (one fully
    inside is a box's label, one fully over it its backdrop), a label past the page's edge."""
    texts, shapes = [], []

    def walk(nodes):
        for n in nodes:
            if not n.get("visible", True):
                continue
            b = n.get("bounds")
            if b and n.get("kind") == "Type":
                texts.append((n.get("name", "")[:24], (b["x"], b["y"], b["x"] + b["width"], b["y"] + b["height"])))
            elif b and n.get("kind") not in ("Layer", "Group") and n.get("fill") not in (None, "None"):
                shapes.append((b["x"], b["y"], b["x"] + b["width"], b["y"] + b["height"]))
            walk(n.get("children") or [])
    walk(doc.get("layers") or [])
    out = []
    inter = lambda a, b: (min(a[2], b[2]) - max(a[0], b[0]), min(a[3], b[3]) - max(a[1], b[1]))  # noqa: E731
    for i, (na, a) in enumerate(texts):
        for nb, b in texts[i + 1:]:
            ix, iy = inter(a, b)
            if ix > tol and iy > tol:
                out.append(f"overlap: {na!r} and {nb!r}")
        area = max(a[2] - a[0], 0) * max(a[3] - a[1], 0)
        for sh in shapes:
            ix, iy = inter(a, sh)
            if area > 0 and ix > tol and iy > tol and 0.08 < ix * iy / area < 0.92:
                out.append(f"covered: {na!r} lies partly over a shape")
                break
    for ab in (doc.get("artboards") or [])[:1]:
        page = (ab["x"], ab["y"], ab["x"] + ab["width"], ab["y"] + ab["height"])
        for na, a in texts:
            if a[0] < page[0] - tol or a[1] < page[1] - tol or a[2] > page[2] + tol or a[3] > page[3] + tol:
                out.append(f"off-page: {na!r}")
    return out


def run_example(cli: str, cid: str, ex: dict) -> dict:
    """Run one example in a fresh engine → {ok, result | error, picture (png bytes) | None}."""
    s = Session(cli=cli)
    env: dict = {}
    try:
        for var, cmd, params in FIXTURES[ex.get("fixture", "blank")]:
            r = s.call("engine.execute", {"command": cmd, "params": resolve(params, env)})
            if var:
                env[var] = r["id"]
        result = None
        for step in ex["calls"]:
            var, cmd, params = (step if len(step) == 3 else (None, *step))
            r = s.call("engine.execute", {"command": cmd, "params": resolve(params, env)})
            if var:
                name, key = var_key(var)
                env[name] = r[key]
            if cmd == cid:
                result = r
        if not any((st if len(st) == 3 else (None, *st))[1] == cid for st in ex["calls"]):
            return {"ok": False, "error": f"the example never calls {cid}"}
        issues = []
        # an example whose flagged layout was looked at and is right says why (`lint_ok`)
        if ex.get("picture", True) and not ex.get("lint_ok"):
            try:
                issues = clashes(s.ex("document.inspect"))
            except Exception:  # noqa: BLE001 (no document)
                pass
        pic = None
        if ex.get("picture", True):
            try:
                e = s.ex("document.export", format="png", scale=2)
                pic = base64.b64decode(e["dataBase64"])
            except Exception:  # no document: nothing to show
                pic = None
        support = os.environ.get("SPLINX_SUPPORT_DIR", "")
        if support and result is not None:
            # where the reader's own files go, not the scratch folder the example ran in
            result = json.loads(json.dumps(result).replace(support, "~/Library/Application Support/Splinx"))
        return {"ok": True, "result": stable(result), "picture": pic, "issues": issues}
    except Exception as e:  # noqa: BLE001
        return {"ok": False, "error": str(e).split(" failed at ")[-1][:400]}
    finally:
        try:
            s.close()
        except Exception:  # noqa: BLE001
            pass


def webp(png: bytes) -> bytes:
    """The picture cropped to what was drawn (a margin round it), as WebP."""
    from PIL import Image, ImageChops
    im = Image.open(io.BytesIO(png)).convert("RGBA")
    flat = Image.new("RGBA", im.size, (255, 255, 255, 255))
    flat.alpha_composite(im)
    box = ImageChops.difference(flat.convert("RGB"), Image.new("RGB", im.size, (255, 255, 255))).getbbox()
    if box:
        m = 28
        box = (max(0, box[0] - m), max(0, box[1] - m), min(im.width, box[2] + m), min(im.height, box[3] + m))
        im = flat.crop(box)
    out = io.BytesIO()
    im.save(out, "WEBP", quality=86, method=6)
    return out.getvalue()


# ---------------------------------------------------------------- MDX writing
def esc(text: str) -> str:
    """Prose for MDX: braces and angle brackets escaped outside `code` spans and $…$ formulas."""
    parts = text.split("`")
    for i in range(0, len(parts), 2):
        bits = re.split(r"(\$[^$\n]+?\$)", parts[i])
        parts[i] = "".join(b if j % 2 else b.replace("{", "\\{").replace("}", "\\}").replace("<", "&lt;")
                           .replace(">", "&gt;") for j, b in enumerate(bits))
    return "`".join(parts) if len(parts) % 2 == 1 else text.replace("`", "'").replace("{", "\\{").replace("}", "\\}").replace("<", "&lt;")


def split_params(spec: str) -> tuple[str, str]:
    """`{a, b?} what it does → {result}` → (the parameter block, the rest)."""
    spec = (spec or "").strip()
    if not spec.startswith("{"):
        return "", spec
    depth = 0
    for i, ch in enumerate(spec):
        depth += ch == "{"
        depth -= ch == "}"
        if depth == 0:
            return spec[: i + 1], spec[i + 1:].strip()
    return spec, ""


def attr(s: str) -> str:
    return s.replace('"', "&quot;")


def click_path(entry, tools_by_icon) -> str:
    steps = [f'<Ui kind="menu">{esc(p)}</Ui>' for p in entry["path"]]
    steps.append(f"<Ui>{esc(entry['label'])}</Ui>")
    return "<Click>" + "".join(steps) + "</Click>"


def keys(sc: str) -> str:
    sc = sc.replace("Cmd+", "⌘").replace("Shift+", "⇧").replace("Alt+", "⌥").replace("Ctrl+", "⌃")
    return "<Kbd>{" + json.dumps(sc, ensure_ascii=False) + "}</Kbd>"


def tool_for(c, tools):
    """The tool that draws what a shape command makes (`shape.rectangle` → the Rectangle Tool)."""
    if c["id"].split(".")[0] not in ("shape",):
        return None
    want = c["label"].lower()
    for t in tools:
        if t["label"].lower().removesuffix(" tool") == want:
            return t
    return None


def anchor(cid: str) -> str:
    return cid.replace(".", "-")


def intros():
    spec = importlib.util.spec_from_file_location("areas", SITE / "reference" / "areas.py")
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod.INTROS, mod.GROUP_INTROS


def page_for(area, cmds, menus, examples, results, tools=()) -> str:
    title = AREA_TITLES.get(area, area)
    intro = intros()[0].get(area)
    lead = re.match(r"(.+?\.)(\s|$)", intro or "")
    desc = lead.group(1) if lead else f"The {area}.* commands."
    rest = (intro or "")[len(lead.group(0)):].strip() if lead else intro
    out = [f"---\ntitle: {json.dumps(title)}\ndescription: {json.dumps(desc)}\n---\n",
           "{/* generated by scripts/reference.py from the engine and the app: do not edit */}\n"]
    if rest:
        out.append(esc(rest) + "\n")
    out.append(f"Each entry below gives the command's id, where it is in the app, its parameters and result, and an example that runs in a headless engine with the picture it draws.\n")
    for c in sorted(cmds, key=lambda c: c["id"]):
        cid = c["id"]
        out.append(f"### {esc(c['label'])} [#{anchor(cid)}]\n")
        meta = [f"`{cid}`"]
        m = menus.get(cid)
        if m:
            meta.append(click_path(m, None))
        t = tool_for(c, tools)
        if t:
            meta.append(f'<Ui kind="tool" icon="{t["icon"]}">{esc(t["label"])}</Ui>' + (" " + keys(t["shortcut"]) if t.get("shortcut") else ""))
        sc = (m or {}).get("shortcut") or c.get("shortcut")
        if sc:
            meta.append(keys(sc))
        out.append(" · ".join(meta) + "\n")
        sig, rest = split_params(c.get("params") or "")
        if sig:
            out.append("```text\n" + sig + "\n```\n")
        if rest:
            out.append(esc(rest) + "\n")
        ex, res = examples.get(cid), results.get(cid)
        if ex and res and res.get("ok"):
            out.append(f'<Example title={json.dumps(ex.get("title", c["label"]))}>\n')
            out.append("```python\n" + code_for(ex) + "\n```\n")
            if res.get("picture"):
                out.append(f'<Shot name="ref/{anchor(cid)}" small alt={json.dumps("The result of " + cid)} />\n')
            if res.get("result") not in (None, {}, []):
                txt = json.dumps(res["result"], ensure_ascii=False)
                if len(txt) > 600:
                    txt = txt[:600] + " …"
                out.append("Returns:\n\n```json\n" + txt + "\n```\n")
            out.append("</Example>\n")
    return "\n".join(out)


def examples_text(results: dict) -> str:
    """`data/examples.json`: the commands in order, each result's keys as the engine returned them, so a page drawn
    from a kept result (one not run again under --only) shows its keys in the same order as one just run."""
    return json.dumps(dict(sorted(results.items())), indent=1, ensure_ascii=False) + "\n"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--check", action="store_true")
    ap.add_argument("--only", help="run the examples of these areas only (comma separated)")
    ap.add_argument("--lint", action="store_true", help="run every example and list layout clashes in its picture")
    ap.add_argument("--try", dest="try_", help="run the examples of these areas, print each result, write nothing")
    a = ap.parse_args()
    cli = os.environ.get("SPLINX_CLI") or str(REPO / "target" / "release" / "splinx-cli")
    # examples that save (templates, inserts, preferences) write into a scratch support folder, never the reader's
    import tempfile
    os.environ["SPLINX_SUPPORT_DIR"] = tempfile.mkdtemp(prefix="sx-docs-support-")

    s = Session(cli=cli)
    cmds = s.call("engine.commands", {})
    s.close()
    app = json.loads((DATA / "app.json").read_text())
    DATA.mkdir(exist_ok=True)
    (DATA / "commands.json").write_text(json.dumps([{k: c[k] for k in ("id", "label", "menu", "shortcut", "params")} for c in cmds], indent=1, ensure_ascii=False) + "\n")
    menus = {}
    for e in app["menus"]:
        if e.get("command") and not e.get("params") and e["command"] not in menus:
            menus[e["command"]] = e
    for e in app["menus"]:
        if e.get("command") and e["command"] not in menus:
            menus[e["command"]] = e

    examples = load_examples()
    if a.lint:
        n = 0
        for cid, ex in sorted(examples.items()):
            r = run_example(cli, cid, ex)
            for m in (r.get("issues") or []) if r["ok"] else [f"FAIL {r['error']}"]:
                print(f"{cid}: {m}")
                n += 1
        print(f"{n} issues in {len(examples)} examples")
        sys.exit(0)
    if a.try_:
        areas = set(a.try_.split(","))
        ok = bad = 0
        for cid, ex in sorted(examples.items()):
            if cid.split(".")[0] not in areas:
                continue
            r = run_example(cli, cid, ex)
            if r["ok"]:
                ok += 1
                res = json.dumps(r["result"], ensure_ascii=False)[:160]
                print(f"  ok   {cid}  picture={'yes' if r['picture'] else 'no'}  → {res}")
                if r["picture"] and os.environ.get("SX_TRY_PICTURES"):
                    d = Path(os.environ["SX_TRY_PICTURES"])
                    d.mkdir(parents=True, exist_ok=True)
                    (d / f"{anchor(cid)}.webp").write_bytes(webp(r["picture"]))
            else:
                bad += 1
                print(f"  FAIL {cid}: {r['error']}")
        ids = {c["id"] for c in cmds if c["id"].split(".")[0] in areas}
        missing = sorted(ids - set(examples))
        print(f"{ok} ok, {bad} failing, {len(missing)} without an example" + (": " + ", ".join(missing) if missing else ""))
        sys.exit(1 if bad else 0)
    only = set(a.only.split(",")) if a.only else None
    old = json.loads((DATA / "examples.json").read_text()) if (DATA / "examples.json").exists() else {}
    results, failures = {}, []
    MEDIA.mkdir(parents=True, exist_ok=True)
    for cid, ex in sorted(examples.items()):
        if only and cid.split(".")[0] not in only and cid in old:
            results[cid] = old[cid]
            continue
        r = run_example(cli, cid, ex)
        if not r["ok"]:
            failures.append((cid, r["error"]))
            results[cid] = {"ok": False, "error": r["error"]}
            continue
        pic = r.pop("picture")
        if pic:
            data = webp(pic)
            f = MEDIA / f"{anchor(cid)}.webp"
            if not f.exists() or f.read_bytes() != data:
                f.write_bytes(data)
        results[cid] = {"ok": True, "result": r["result"], "picture": bool(pic)}
        if r.get("issues"):
            failures.append((cid, "layout: " + "; ".join(r["issues"])))
    (DATA / "examples.json").write_text(examples_text(results))

    # pages
    by_area: dict[str, list] = {}
    for c in cmds:
        by_area.setdefault(c["id"].split(".")[0], []).append(c)
    grouped = [ar for _, ars in GROUPS for ar in ars]
    missing_intro = sorted(ar for ar in by_area if ar not in intros()[0])
    if missing_intro:
        raise SystemExit(f"areas without an introduction in reference/areas.py: {', '.join(missing_intro)}")
    for ar in sorted(by_area):
        if ar not in grouped:
            raise SystemExit(f"area {ar} is in no group: add it to GROUPS in scripts/reference.py")
    PAGES.mkdir(parents=True, exist_ok=True)
    written = {}
    for ar, cs in by_area.items():
        written[f"{ar}.mdx"] = page_for(ar, cs, menus, examples, results, app["tools"])
    pages = []
    for g, ars in GROUPS:
        present = [x for x in ars if x in by_area]
        if present:
            pages.append(f"---{g}---")
            pages += present
    written["meta.json"] = json.dumps({"title": "Commands", "pages": pages}, indent=2) + "\n"
    total = len(cmds)
    covered = sum(1 for c in cmds if results.get(c["id"], {}).get("ok"))
    gi = intros()[1]
    rows = "\n".join(
        f"| **{g}**<br/>{gi.get(g, '')} | " + ", ".join(f"[{AREA_TITLES.get(x, x)}](/docs/reference/commands/{x})" for x in ars if x in by_area) + " |"
        for g, ars in GROUPS)
    written["index.mdx"] = (
        "---\ntitle: \"Commands\"\ndescription: \"Every command of the engine: what it takes, what it returns, where it is in the app, with an example.\"\n---\n\n"
        "{/* generated by scripts/reference.py: do not edit */}\n\n"
        "Everything Splinx does is a command: the menus, the panels, the tools, Python and the agent all run the same ones. "
        "Each entry gives the command's id, its place in the menus with its shortcut, its parameters and result, and an example "
        "that runs in a headless engine; the picture is what that example draws. "
        "A parameter whose name is a Python keyword (`from`, `in`, `global`) goes in a dictionary: "
        "`s.ex(\"connector.create\", **{\"from\": a}, to=b)`.\n\n"
        f"{covered} of {total} commands have an example so far.\n\n| Area | Commands |\n|---|---|\n{rows}\n")
    stale = []
    for name, text in written.items():
        f = PAGES / name
        if not f.exists() or f.read_text() != text:
            stale.append(name)
            f.write_text(text)
    for f in PAGES.glob("*.mdx"):
        if f.name not in written:
            f.unlink()
            stale.append(f.name)

    pending = {l.strip() for l in PENDING.read_text().splitlines() if l.strip() and not l.startswith("#")} if PENDING.exists() else set()
    missing = sorted(c["id"] for c in cmds if c["id"] not in examples and c["id"] not in pending)
    unknown = sorted(k for k in examples if k not in {c["id"] for c in cmds})
    print(f"{covered}/{total} commands have a working example; {len(failures)} failing; {len(missing)} missing beyond pending.txt")
    for cid, err in failures:
        print(f"  FAIL {cid}: {err}")
    for k in unknown:
        print(f"  UNKNOWN example for {k}")
    if a.check:
        # a picture almost all one colour, or the same as another on its page, tells the reader nothing
        from picture_check import known, problems
        pics: dict[str, list] = {}
        for cid, r in sorted(results.items()):
            if r.get("ok") and r.get("picture"):
                pics.setdefault(cid.split(".")[0], []).append((cid, MEDIA / f"{anchor(cid)}.webp"))
        poor = [p for p in problems(pics) if p.split(" ", 2)[1] not in known(KNOWN_PICTURES)]
        for p in poor:
            print(f"  PICTURE {p}")
        bad = failures or missing or unknown or poor
        if missing:
            print("  missing an example: " + ", ".join(missing[:40]) + (" …" if len(missing) > 40 else ""))
        if bad:
            sys.exit(1)


if __name__ == "__main__":
    main()
