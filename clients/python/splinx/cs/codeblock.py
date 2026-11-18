"""Source code with syntax colours, typeset as one monospace block.

The code is tokenised, coloured by token kind and set in a single LaTeX run that is cached like labels, so even
long listings stay quick. Use it for code on slides and in explainer videos, where it can be typed in or written
glyph by glyph.

    sx.code(SRC, 20, 30, 9)                         # Python, line numbers, a backing panel
    sx.play(sx.Type(lambda: sx.code(SRC, 20, 30, 9)), duration=3)   # typed glyph by glyph

Captured for a transition, the block is one shape per glyph in reading order, so ``sx.Type`` types it and
``sx.Write`` writes it.
"""
from __future__ import annotations

import keyword
import re

from .. import check as _check
from .. import draw as _draw
from ..tex import render, xform

__all__ = ["code", "tokens", "THEME"]

# Token colours (readable on white and on the light panel).
THEME = {
    "keyword": "#0500B5",
    "builtin": "#7A3EB1",
    "string": "#2E7D32",
    "comment": "#8A8698",
    "number": "#0B7EC1",
    "definition": "#3B5BDB",
    "call": "#1B6B8F",
    "decorator": "#5C5AD6",
    "text": "#1F1F1F",
    "lineno": "#A7A4B3",
    "panel": "#F4F5FA",
}

_BUILTINS = {"print", "len", "range", "enumerate", "zip", "map", "filter", "sum", "min", "max", "abs", "sorted",
             "list", "dict", "set", "tuple", "int", "float", "str", "bool", "type", "isinstance", "open", "iter",
             "next", "any", "all", "round", "super", "object", "self", "cls"}
_TOKEN = re.compile(r"""
    (?P<comment>\#[^\n]*)
  | (?P<string>[rRbBfFuU]{0,2}(?:'''[\s\S]*?'''|\"\"\"[\s\S]*?\"\"\"|'(?:\\.|[^'\\\n])*'?|"(?:\\.|[^"\\\n])*"?))
  | (?P<number>\b(?:0[xX][0-9a-fA-F_]+|\d[\d_]*\.?\d*(?:[eE][-+]?\d+)?|\.\d+(?:[eE][-+]?\d+)?)j?\b)
  | (?P<decorator>@[A-Za-z_][\w.]*)
  | (?P<name>[A-Za-z_]\w*)
  | (?P<space>[ \t]+)
  | (?P<newline>\n)
  | (?P<other>.)
""", re.VERBOSE)


def tokens(src: str, language: str = "python") -> list:
    """Splits source code into a list of ``(kind, text)`` tokens covering all of ``src``.

    The kinds are the keys of :data:`THEME` (``"text"`` for the rest, spaces
    and newlines as ``"space"`` / ``"newline"``). ``language="plain"``: no keywords, names or calls."""
    out, prev_kw = [], None
    py = language == "python"
    for m in _TOKEN.finditer(src):
        kind, text = m.lastgroup, m.group()
        if kind == "name":
            if not py:
                kind = "text"
            elif prev_kw in ("def", "class"):
                kind = "definition"
            elif keyword.iskeyword(text) or text in ("match", "case"):
                kind = "keyword"
            elif text in _BUILTINS:
                kind = "builtin"
            elif src[m.end():m.end() + 1] == "(":
                kind = "call"
            else:
                kind = "text"
        elif kind == "decorator" and not py:
            kind = "text"
        elif kind == "other":
            kind = "text"
        if kind not in ("space",):
            prev_kw = text if kind == "keyword" else None
        out.append((kind, text))
    return out


_ESC = {"\\": r"\textbackslash{}", "{": r"\{", "}": r"\}", "$": r"\$", "&": r"\&", "#": r"\#", "^": r"\^{}",
        "_": r"\_", "~": r"\textasciitilde{}", "%": r"\%", "'": r"\textquotesingle{}", "`": r"\textasciigrave{}",
        "-": "-{}", "<": r"\textless{}", ">": r"\textgreater{}", '"': r"\textquotedbl{}", " ": r"\ ",
        "\t": r"\ \ \ \ "}


def _latex_text(s: str) -> str:
    return "".join(_ESC.get(c, c) for c in s)


def _line_latex(toks, theme) -> str:
    out = []
    for kind, text in toks:
        body = _latex_text(text)
        col = theme.get(kind, theme["text"]) if kind not in ("space",) else None
        out.append(rf"\textcolor[HTML]{{{col[1:].upper()}}}{{{body}}}" if col else body)
    return "".join(out) or r"\strut"


def code(src: str, x: float, y: float, size: float = 9.0, language: str = "python", numbers: bool = True,
         panel: bool = True, pad: float = 8.0, leading: float = 1.3, theme: dict | None = None, start: int = 1):
    """Draws source code with syntax colours as one monospace block, and returns its box.

    The block of ``src`` (``language``: ``"python"`` or ``"plain"``) has its top-left corner at ``(x, y)``, with
    ``leading`` times ``size`` from line to line, line numbers from ``start`` (``numbers=False``: none) and a
    rounded backing ``panel`` ``pad`` pt around it. ``theme``: colours by token kind (see :data:`THEME`).
    Returns the block's box ``(x0, y0, x1, y1)``."""
    th = {**THEME, **(theme or {})}
    lines = src.expandtabs(4).rstrip("\n").split("\n")
    per_line, cur = [[]], tokens("\n".join(lines), language)
    for kind, text in cur:
        if kind == "newline":
            per_line.append([])
            continue
        # a token spanning lines (a triple-quoted string): split it at its newlines
        parts = text.split("\n")
        for k, part in enumerate(parts):
            if k:
                per_line.append([])
            if part:
                per_line[-1].append((kind, part))
    rows = []
    for i, toks in enumerate(per_line):
        num = rf"\textcolor[HTML]{{{th['lineno'][1:].upper()}}}{{{start + i}}}&" if numbers else ""
        rows.append(num + _line_latex(toks, th))
    cols = r"@{}r@{\hspace{1.4em}}l@{}" if numbers else r"@{}l@{}"
    latex = (rf"\ttfamily\renewcommand{{\arraystretch}}{{{leading / 1.2:.3f}}}"
             rf"\begin{{tabular}}{{{cols}}}" + r"\\".join(rows) + r"\end{tabular}")
    t = render(latex, 10.0)
    sc = size / 10.0
    w, h = t["width"] * sc, t["height"] * sc
    tx, top = x + (pad if panel else 0.0), y + (pad if panel else 0.0)
    box = (x, y, tx + w + (pad if panel else 0.0), top + h + (pad if panel else 0.0))
    if panel:
        _draw.rect(x, y, box[2] - x, box[3] - y, radius=min(6.0, pad), fill=th["panel"], stroke=None)
    _check.add(_check.Item("text", (tx, top, tx + w, top + h), _draw._origin(), label=src[:40], size=size))
    ses = _draw.session()
    if getattr(ses, "kind", "") == "capture":
        # one shape per glyph, in reading order (so Type and Write go character by character)
        for dd, col in t["paths"]:
            ses.queue("path.create", d=xform(dd, sc, 0, 0, sc, tx, top), closed=True, appearance={"fill": col, "stroke": None})
        return box
    by: dict = {}
    for dd, col in t["paths"]:
        by.setdefault(col, []).append(xform(dd, sc, 0, 0, sc, tx, top))
    tag = _draw._label_tag(src[:80], size, pieces=len(by) > 1)
    for col, ds in by.items():
        ses.queue("path.create", d=" ".join(ds), closed=True, appearance={"fill": col, "stroke": None}, label=tag)
    return box
