"""LaTeX typeset into glyph outlines, as path data in points with the origin at the top left.

Every LaTeX label a figure draws passes through here. A label is typeset to PDF with tectonic, converted to SVG with
pdftocairo and read back as one path per glyph, which is what lets transitions trace, pair and morph the glyphs of
equations. :func:`splinx.draw.tex` and the annotations of :mod:`splinx.annotate` build on it.

``render(tex, size)`` returns ``{"paths": [(d, fill)], "glyphs": [{"id", "tag"}], "width", "height", "baseline"}``:
one path per glyph (or rule), and for each its identity (the same glyph of the same font at the same size has the
same id) and the name of the ``\\morphid{name}{…}`` around it, if any (transitions pair glyphs by these). Results are cached on
disk (``$SPLINX_TEX_CACHE``, default ``tex`` in the cache folder, see :mod:`splinx.storage`) by preamble, size and source. Change the
preamble with :func:`set_preamble` (fonts, colours, macros).
"""
from __future__ import annotations

import hashlib
import os
import re
import subprocess
import threading
import xml.etree.ElementTree as ET
from pathlib import Path

import numpy as np

from . import storage

__all__ = ["LatexError", "escape", "render", "set_preamble", "xform", "NUM", "strip_morphid", "tag_parts"]

CACHE = Path(storage.cache_dir(storage.TEX))
PREAMBLE = r"""\documentclass[border=0pt]{standalone}
\usepackage[T1]{fontenc}
\usepackage{lmodern}\usepackage{amsmath,amssymb,graphicx}
\usepackage{xcolor}
\usepackage{cancel}
\begin{document}
"""
NS = {"svg": "http://www.w3.org/2000/svg", "xlink": "http://www.w3.org/1999/xlink"}
NUM = re.compile(r"[-+]?(?:\d*\.\d+|\d+\.?)(?:[eE][-+]?\d+)?")
_MEMO: dict[tuple, dict] = {}


class LatexError(ValueError):
    """The error raised for a label LaTeX could not typeset, carrying the label and the first error line of the log."""


def escape(tex: str) -> str:
    """Escape the characters that silently break a one-line label, unless already escaped.

    They are ``%``, which starts a comment and cuts the rest of the label off, and ``#``, a macro parameter.
    ``&`` is left alone, since it is valid in ``array`` and ``aligned``."""
    out = []
    for i, ch in enumerate(tex):
        if ch in "%#" and (i == 0 or tex[i - 1] != "\\"):
            out.append("\\" + ch)
        else:
            out.append(ch)
    return "".join(out)


def _first_error(log: str) -> str:
    """The `! …` line of a TeX log, with the next line for context, else the last non-empty line."""
    lines = [l.rstrip() for l in log.splitlines()]
    for i, l in enumerate(lines):
        if l.startswith("!") or "error:" in l:
            msg = re.sub(r"^\S+\.tex:\d+:\s*", "", l.lstrip("! ").replace("error: ", ""))
            nxt = next((x.strip() for x in lines[i + 1:i + 3] if x.strip().startswith("l.")), "")
            return f"{msg}{f' ({nxt})' if nxt else ''}"
    tail = [l for l in lines if l.strip()]
    return tail[-1] if tail else "unknown error"


_MORPHID = "\\morphid{"


def _group(s: str, i: int):
    """The balanced ``{…}`` starting at s[i] == '{': (its contents, the index after it), or None."""
    if i >= len(s) or s[i] != "{":
        return None
    depth = 0
    for j in range(i, len(s)):
        ch = s[j]
        if ch == "\\":
            continue
        if ch == "{" and (j == 0 or s[j - 1] != "\\"):
            depth += 1
        elif ch == "}" and s[j - 1] != "\\":
            depth -= 1
            if depth == 0:
                return s[i + 1:j], j + 1
    return None


def _morphids(tex: str, wrap) -> str:
    """Every ``\\morphid{name}{body}`` replaced by ``wrap(name, body)`` (bodies first, so they may nest)."""
    out, i = [], 0
    while True:
        k = tex.find(_MORPHID, i)
        if k < 0:
            out.append(tex[i:])
            return "".join(out)
        name = _group(tex, k + len(_MORPHID) - 1)
        body = _group(tex, name[1]) if name else None
        if not body:
            out.append(tex[i:k + len(_MORPHID)])
            i = k + len(_MORPHID)
            continue
        out.append(tex[i:k])
        out.append(wrap(name[0].strip(), _morphids(body[0], wrap)))
        i = body[1]


def tag_parts(tex: str, parts) -> str:
    """Wrap every occurrence of each LaTeX part in a ``\\morphid{tag}{part}`` tag.

    ``parts`` is ``[(part, tag)]``. Longer parts go first, and a part inside one already wrapped is left alone."""
    held: list[str] = []
    for part, tag in sorted(parts, key=lambda pt: -len(pt[0])):
        if not part or part not in tex:
            continue
        held.append("\\morphid{%s}{%s}" % (tag, part))
        tex = tex.replace(part, f"\x00{len(held) - 1}\x00")
    for k in range(len(held) - 1, -1, -1):
        tex = tex.replace(f"\x00{k}\x00", held[k])
    return tex


_OPERATORS = ("+", "-", "=", "<", ">", "\\pm", "\\mp", "\\cdot", "\\times", "\\le", "\\ge", "\\ne",
              "\\approx", "\\to", "\\equiv", "\\sim")


def _operator_first(body: str) -> bool:
    """Does a tagged part start with a binary operator or a relation (spaced by TeX as one)?"""
    return body.lstrip().startswith(_OPERATORS)


def strip_morphid(tex: str) -> str:
    """Return the LaTeX without its ``\\morphid{name}{…}`` tags.

    Their bodies are kept, in braces unless they start with an operator."""
    return _morphids(tex, lambda name, body: body if _operator_first(body) else "{" + body + "}")


def strip_cancel(tex: str) -> str:
    r"""Return the LaTeX with every ``\cancel{…}`` replaced by what it strikes (as equation steps show a step's
    source: the strike is drawn by the transition into the next step)."""
    out, i, mark = [], 0, "\\cancel{"
    while True:
        k = tex.find(mark, i)
        if k < 0:
            out.append(tex[i:])
            return "".join(out)
        body = _group(tex, k + len(mark) - 1)
        if body is None:
            out.append(tex[i:k + len(mark)])
            i = k + len(mark)
            continue
        out.append(tex[i:k])
        out.append(strip_cancel(body[0]))
        i = body[1]


def _tag_colour(i: int):
    return (4 * (i % 60 + 1), 4 * (i // 60), 8)


def set_preamble(preamble: str):
    """Use this LaTeX preamble (up to and including ``\\begin{document}``) for every later render."""
    global PREAMBLE
    PREAMBLE = preamble
    _MEMO.clear()


# The page is typeset this many times larger (\scalebox) and the outlines scaled back: pdftocairo hints glyphs to its
# unit grid, which at 1 unit = 1 pt moved and resized glyphs by up to half a point (a glyph came out differently in
# two labels). The engine (crates/engine/src/tex.rs) does the same, with the same cache names.
PAGE_SCALE = 10


def _with_graphicx(head: str) -> str:
    if "graphicx" in head:
        return head
    i = head.rfind("\\begin{document}")
    return head if i < 0 else head[:i] + "\\usepackage{graphicx}\n" + head[i:]


# The document writes its box's height and depth to the log on a line of its own (``splinx-box <ht>pt,<dp>pt``): the
# baseline, which the glyphs alone don't give (an equation may start with a fraction, whose numerator comes first). It is
# kept on the cached page as ``data-baseline`` (in its units, PDF points). The engine (crates/engine/src/tex.rs) does the
# same.
BOX_LINE = "splinx-box"


def _baseline_from_log(log: str):
    """The baseline (the box's height in PDF points) from a LaTeX log's :data:`BOX_LINE`, or None."""
    for line in log.splitlines():
        line = line.strip()
        if line.startswith(BOX_LINE):
            ht = line[len(BOX_LINE):].strip().split(",")[0]
            if ht.endswith("pt"):
                try:
                    return float(ht[:-2]) * 72 / 72.27  # TeX points -> PDF points
                except ValueError:
                    return None
    return None


def _with_baseline(svg: str, baseline: float) -> str:
    """The page's SVG with its baseline recorded on the root (``data-baseline``)."""
    return svg.replace("<svg ", f'<svg data-baseline="{baseline:.4f}" ', 1)


def _cache_key(tex: str, size: float) -> str:
    return hashlib.sha1(f"{PREAMBLE}|{size}|x{PAGE_SCALE}|{tex}".encode()).hexdigest()[:16]


def _page(path: Path):
    """The SVG page at ``path`` parsed, or None when it is missing or isn't a whole page (cut short or garbled: a
    writer that crashed, a full disk, a cache written before entries were published atomically)."""
    try:
        root = ET.parse(path).getroot()
    except (OSError, ET.ParseError):
        return None
    vb = root.get("viewBox", "").split()
    if len(vb) != 4 or not all(NUM.fullmatch(v) for v in vb):
        return None
    return root


def _publish(part: Path, entry: Path):
    """Move the finished ``part`` into the cache as ``entry`` in one step (same folder: an atomic rename), so a
    reader in another thread or process sees the whole page or none. On Windows the rename fails while someone has
    the entry open; it was typeset from the same source, so theirs is as good as ours."""
    try:
        os.replace(part, entry)
    except OSError:
        if _page(entry) is None:
            raise


# LaTeX compiles in this process, and whether the hint about changing numbers was given
_COMPILES = [0, False]
HINT_AFTER = 25


def _note_compile(tex: str):
    """Count a compile; after :data:`HINT_AFTER` different labels, say once that a number changing every frame is
    much quicker with ``sx.decimal`` or ``sx.text`` (each new string is a full LaTeX run, ~0.5–1 s)."""
    _COMPILES[0] += 1
    if _COMPILES[0] >= HINT_AFTER and not _COMPILES[1]:
        _COMPILES[1] = True
        import sys
        print(f"note: {_COMPILES[0]} different LaTeX labels typeset (each a LaTeX run, about a second). For numbers "
              "that change every frame use sx.decimal(value, x, y, size, prefix=r\"$x = $\") or sx.text: they set "
              f"cached characters instead. Last label: {tex[:60]!r}", file=sys.stderr, flush=True)


def _typeset(tex: str, size: float, key: str, entry: Path):
    """Typeset ``tex`` into the cache entry ``entry``; → its parsed page. Workers typesetting the same label at once
    (frames, mp4, several scripts) each compile under names of their own and publish the finished SVG atomically."""
    _note_compile(tex)
    tag = f"{key}-{os.getpid()}-{threading.get_ident()}-{os.urandom(4).hex()}"
    src = CACHE / f"{tag}.tex"
    src.write_text(_with_graphicx(PREAMBLE) + f"\\fontsize{{{size}}}{{{size * 1.2:.2f}}}\\selectfont\n"
                   f"\\sbox0{{\\scalebox{{{PAGE_SCALE}}}{{{tex}}}}}\\immediate\\write-1{{{BOX_LINE} \\the\\ht0,\\the\\dp0}}"
                   "\\usebox0\n\\end{document}\n")
    try:
        r = subprocess.run(["tectonic", "-X", "compile", "--keep-logs", str(src)], cwd=CACHE, capture_output=True, text=True)
        if r.returncode:
            raise LatexError(f"LaTeX can't typeset {tex!r}: {_first_error(r.stderr + chr(10) + r.stdout)}")
        part = CACHE / f"{tag}.svg"
        subprocess.run(["pdftocairo", "-svg", str(src.with_suffix(".pdf")), str(part)], check=True)
        try:
            baseline = _baseline_from_log(src.with_suffix(".log").read_text(errors="replace"))
        except OSError:
            baseline = None
        if baseline is not None:
            part.write_text(_with_baseline(part.read_text(), baseline))
        root = _page(part)
        if root is None:
            raise RuntimeError(f"pdftocairo wrote no readable SVG for {tex!r}")
        _publish(part, entry)
        storage.note_write(CACHE, storage.cap(storage.TEX))  # a counter; now and then a sweep on another thread
        return root
    finally:
        for ext in (".tex", ".pdf", ".svg", ".log"):
            src.with_suffix(ext).unlink(missing_ok=True)


def _svg_root(tex: str, size: float):
    """The typeset page of ``tex`` at ``size`` (an SVG root element), from the disk cache when it holds a whole
    page; a broken entry is typeset again and replaced."""
    CACHE.mkdir(parents=True, exist_ok=True)
    key = _cache_key(tex, size)
    entry = CACHE / f"{key}.svg"
    root = _page(entry)
    if root is None or root.get("data-baseline") is None:  # broken, or from before TeX's baseline was kept
        return _typeset(tex, size, key, entry)
    storage.touch(entry)  # recently used, for the size cap (a stat; a write at most once a day)
    return root


def _svg(tex: str, size: float) -> Path:
    """The cache entry (an SVG file) of ``tex`` at ``size``, typeset first when missing or broken."""
    _svg_root(tex, size)
    return CACHE / f"{_cache_key(tex, size)}.svg"


def _xform_slow(d: str, a, b, c, dd, e, f) -> str:
    out, toks = [], re.findall(r"[MLCZ]|" + NUM.pattern, d)
    i = 0
    while i < len(toks):
        t = toks[i]
        if t in "MLCZ":
            out.append(t)
            i += 1
            continue
        x, y = float(toks[i]), float(toks[i + 1])
        out.append(f"{a * x + c * y + e:.3f},{b * x + dd * y + f:.3f}")
        i += 2
    return " ".join(out)


_PARSED: dict = {}  # path data → (template, x, y): glyph outlines are parsed once, not per label per frame
_TOKEN = re.compile(r"[MLCZ]|" + NUM.pattern)


def _parse(d: str):
    hit = _PARSED.get(d)
    if hit is None:
        parts, nums = [], []
        toks = _TOKEN.findall(d)
        i = 0
        while i < len(toks):
            t = toks[i]
            if t in "MLCZ":
                parts.append(t)
                i += 1
                continue
            if i + 1 >= len(toks) or toks[i + 1] in "MLCZ":
                return None  # an odd number: the slow path says what's wrong
            nums += (float(t), float(toks[i + 1]))
            parts.append("%.3f,%.3f")
            i += 2
        P = np.array(nums, float).reshape(-1, 2)
        hit = (" ".join(parts), P[:, 0].copy(), P[:, 1].copy())
        if len(_PARSED) > 50_000:
            _PARSED.clear()
        _PARSED[d] = hit
    return hit


def xform(d: str, a, b, c, dd, e, f) -> str:
    """Apply an affine map to absolute M/L/C/Z path data.

    The map is $\\begin{pmatrix} a & c & e \\\\ b & d & f \\end{pmatrix}$, acting on points $(x, y, 1)$."""
    hit = _parse(d)
    if hit is None:
        return _xform_slow(d, a, b, c, dd, e, f)
    tpl, x, y = hit
    if not len(x):
        return tpl
    xy = np.empty((len(x), 2))
    xy[:, 0] = a * x + c * y + e
    xy[:, 1] = b * x + dd * y + f
    return tpl % tuple(xy.ravel().tolist())


def _color(s):
    m = re.match(r"rgb\(([\d.]+)%,\s*([\d.]+)%,\s*([\d.]+)%\)", s or "")
    if not m:
        return None
    return "#" + "".join(f"{round(float(v) * 2.55):02X}" for v in m.groups())


def _glyph_id(d: str) -> str:
    nums = [f"{float(v):.2f}" for v in NUM.findall(d)]
    return hashlib.sha1((re.sub(NUM, "", d) + "|" + ",".join(nums)).encode()).hexdigest()[:12]


def render(tex: str, size: float = 10.0) -> dict:
    """Typeset ``tex`` at ``size`` pt and return its glyph outlines, cached on disk (see the module docs)."""
    tex = escape(tex)
    key = (PREAMBLE, size, tex)
    if key in _MEMO:
        return _MEMO[key]
    # \morphid{name}{…}: its glyphs typeset in a colour of their own, so they can be told apart afterwards
    names: list[str] = []

    def tag(name, body):
        if name not in names:
            names.append(name)
        r, g, b = _tag_colour(names.index(name))
        if _operator_first(body):
            # a group would turn a leading + or = into an ordinary symbol (losing its spacing): no group
            return f"\\begingroup\\color[RGB]{{{r},{g},{b}}}{body}\\endgroup "
        return f"{{\\color[RGB]{{{r},{g},{b}}}{body}}}"

    source = _morphids(tex, tag) if _MORPHID in tex else tex
    colours = {"#" + "".join(f"{v:02X}" for v in _tag_colour(i)): n for i, n in enumerate(names)}
    root = _svg_root(source, size)
    vb = [float(v) for v in root.get("viewBox").split()]
    glyphs = {}
    for g in root.iter("{%s}g" % NS["svg"]):
        gid = g.get("id")
        if gid and gid.startswith("glyph"):
            p = g.find("svg:path", NS)
            glyphs[gid] = p.get("d") if p is not None else ""
    paths, baselines, info = [], [], []

    def walk(node, fill):
        fill = _color(node.get("fill")) or fill
        tag = node.tag.split("}")[1]
        if tag == "defs":
            return
        if tag == "use":
            ref = node.get("{%s}href" % NS["xlink"])[1:]
            x, y = float(node.get("x", 0)), float(node.get("y", 0))
            baselines.append(y)
            if glyphs.get(ref):
                paths.append((xform(glyphs[ref], 1, 0, 0, 1, x, y), fill))
                info.append({"id": _glyph_id(glyphs[ref]), "tag": colours.get(fill)})
        elif tag == "path" and node.get("d"):
            m = [float(v) for v in NUM.findall(node.get("transform", "matrix(1,0,0,1,0,0)"))]
            stroke = node.get("stroke")
            if stroke and stroke != "none":
                # a rule (fraction bar): horizontal stroked segment -> filled rectangle
                pts = [float(v) for v in NUM.findall(node.get("d"))]
                (x1, y1), (x2, y2) = pts[0:2], pts[2:4]
                hw = float(node.get("stroke-width", 0.4)) / 2
                rect = f"M{x1},{y1 - hw} L{x2},{y2 - hw} L{x2},{y2 + hw} L{x1},{y1 + hw} Z"
                paths.append((xform(rect, *m), _color(stroke) or fill))
                info.append({"id": f"rule:{abs(x2 - x1) * m[0] / PAGE_SCALE:.1f}x{abs(2 * hw * m[3]) / PAGE_SCALE:.2f}",
                             "tag": colours.get(_color(stroke) or fill)})
            else:
                paths.append((xform(node.get("d"), *m), fill))
                info.append({"id": "path:" + _glyph_id(node.get("d")), "tag": colours.get(fill)})
        for ch in node:
            walk(ch, fill)

    walk(root, "#000000")
    k = 1.0 / PAGE_SCALE
    paths = [(xform(d, k, 0, 0, k, 0, 0), f) for d, f in paths]
    reported = root.get("data-baseline")
    baseline = float(reported) if reported else (baselines[0] if baselines else vb[3])
    out = {"paths": paths, "glyphs": info, "width": vb[2] * k, "height": vb[3] * k, "baseline": baseline * k}
    _MEMO[key] = out
    return out
