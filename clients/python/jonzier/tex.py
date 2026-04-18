"""LaTeX to glyph outlines: tectonic → PDF → pdftocairo SVG → path data in points (origin top-left).

``render(tex, size)`` returns ``{"paths": [(d, fill)], "width", "height", "baseline"}``. Results are cached on
disk (``$JONZIER_TEX_CACHE``, default ``~/.cache/jonzier/tex``) by preamble, size and source. Change the
preamble with :func:`set_preamble` (fonts, colours, macros).
"""
from __future__ import annotations

import hashlib
import os
import re
import subprocess
import xml.etree.ElementTree as ET
from pathlib import Path

__all__ = ["LatexError", "escape", "render", "set_preamble", "xform", "NUM"]

CACHE = Path(os.environ.get("JONZIER_TEX_CACHE", Path.home() / ".cache" / "jonzier" / "tex"))
PREAMBLE = r"""\documentclass[border=0pt]{standalone}
\usepackage[T1]{fontenc}
\usepackage{lmodern}\usepackage{amsmath,amssymb,graphicx}
\usepackage{xcolor}
\begin{document}
"""
NS = {"svg": "http://www.w3.org/2000/svg", "xlink": "http://www.w3.org/1999/xlink"}
NUM = re.compile(r"[-+]?(?:\d*\.\d+|\d+\.?)(?:[eE][-+]?\d+)?")
_MEMO: dict[tuple, dict] = {}


class LatexError(ValueError):
    """A label LaTeX couldn't typeset: the label and the first error line of the log."""


def escape(tex: str) -> str:
    """Escape the characters that silently break a one-line label: ``%`` (starts a comment, cutting the rest of
    the label off) and ``#`` (a macro parameter), unless already escaped. ``&`` is left alone: it's valid in
    ``array``/``aligned``."""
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


def set_preamble(preamble: str):
    """Use this LaTeX preamble (up to and including ``\\begin{document}``) for every later render."""
    global PREAMBLE
    PREAMBLE = preamble
    _MEMO.clear()


def _svg(tex: str, size: float) -> Path:
    CACHE.mkdir(parents=True, exist_ok=True)
    key = hashlib.sha1(f"{PREAMBLE}|{size}|{tex}".encode()).hexdigest()[:16]
    svg = CACHE / f"{key}.svg"
    if not svg.exists():
        src = CACHE / f"{key}.tex"
        src.write_text(PREAMBLE + f"\\fontsize{{{size}}}{{{size * 1.2:.2f}}}\\selectfont\n{tex}\n\\end{{document}}\n")
        r = subprocess.run(["tectonic", "-X", "compile", str(src)], cwd=CACHE, capture_output=True, text=True)
        if r.returncode:
            src.unlink(missing_ok=True)
            raise LatexError(f"LaTeX can't typeset {tex!r}: {_first_error(r.stderr + chr(10) + r.stdout)}")
        subprocess.run(["pdftocairo", "-svg", str(src.with_suffix(".pdf")), str(svg)], check=True)
    return svg


def xform(d: str, a, b, c, dd, e, f) -> str:
    """Apply the affine [a c e; b d f] to absolute M/L/C/Z path data."""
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


def _color(s):
    m = re.match(r"rgb\(([\d.]+)%,\s*([\d.]+)%,\s*([\d.]+)%\)", s or "")
    if not m:
        return None
    return "#" + "".join(f"{round(float(v) * 2.55):02X}" for v in m.groups())


def render(tex: str, size: float = 10.0) -> dict:
    tex = escape(tex)
    key = (PREAMBLE, size, tex)
    if key in _MEMO:
        return _MEMO[key]
    root = ET.parse(_svg(tex, size)).getroot()
    vb = [float(v) for v in root.get("viewBox").split()]
    glyphs = {}
    for g in root.iter("{%s}g" % NS["svg"]):
        gid = g.get("id")
        if gid and gid.startswith("glyph"):
            p = g.find("svg:path", NS)
            glyphs[gid] = p.get("d") if p is not None else ""
    paths, baselines = [], []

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
            else:
                paths.append((xform(node.get("d"), *m), fill))
        for ch in node:
            walk(ch, fill)

    walk(root, "#000000")
    out = {"paths": paths, "width": vb[2], "height": vb[3], "baseline": baselines[0] if baselines else vb[3]}
    _MEMO[key] = out
    return out
