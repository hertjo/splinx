"""Numbers and short arithmetic set from single glyphs (each typeset once, ever): matrices can show any value, ticking
every frame, without running LaTeX per number. Fractions are stacked by hand (numerator, rule, denominator at
script size, the rule on the math axis); expressions (``2·3 + (−1)·4 = 2``) are spaced like TeX's binary operators
and relations. Anything else is LaTeX, typeset whole (and cached)."""
from __future__ import annotations

from fractions import Fraction

import numpy as np

from .. import check as _check
from .. import draw as _draw
from ..tex import render, xform
from ._numbers import as_fraction

__all__: list = []

_AXIS = 2.5      # the math axis above the baseline, at size 10
_RULE = 0.4      # fraction rule thickness
_GAP = 1.0       # rule to numerator / denominator
_SCRIPT = 0.7    # numerator and denominator size
_BIN = 2.22      # space around a binary operator
_REL = 2.78      # space around a relation
_GLYPHS: dict = {}
_ARTS: dict = {}


def _glyph(ch: str) -> dict:
    g = _GLYPHS.get(ch)
    if g is None:
        src = {"-": "-", "%": r"\%"}.get(ch, ch)
        t = render(f"${src}$", 10.0)
        g = _GLYPHS[ch] = t
    return g


class Art:
    """Outlines of a piece of math at size 10 with its baseline at y = 0 and its left edge at x = 0:
    ``glyphs`` [(path d, glyph id)], ``w``, ``asc`` (above the baseline), ``desc`` (below)."""

    __slots__ = ("glyphs", "w", "asc", "desc", "d")

    def __init__(self, glyphs, w, asc, desc):
        self.glyphs, self.w, self.asc, self.desc = glyphs, w, asc, desc
        self.d = " ".join(g for g, _ in glyphs)


class _Builder:
    def __init__(self):
        self.glyphs, self.x, self.top, self.bottom = [], 0.0, 0.0, 0.0

    def put(self, t: dict, k: float = 1.0, dy: float = 0.0):
        """A typeset piece ``t`` (a render result) at the cursor, scaled k, its baseline moved down by dy."""
        top = dy - t["baseline"] * k
        info = t["glyphs"]
        for i, (d, _) in enumerate(t["paths"]):
            gid = info[i]["id"] if i < len(info) else f"p{i}"
            self.glyphs.append((xform(d, k, 0, 0, k, self.x, top), gid))
        self.top = min(self.top, top)
        self.bottom = max(self.bottom, top + t["height"] * k)
        self.x += t["width"] * k

    def chars(self, s: str, k: float = 1.0, dy: float = 0.0):
        for ch in s:
            self.put(_glyph(ch), k, dy)

    def rule(self, x0, x1, y0, y1):
        d = f"M{x0:.3f},{y0:.3f} L{x1:.3f},{y0:.3f} L{x1:.3f},{y1:.3f} L{x0:.3f},{y1:.3f} Z"
        self.glyphs.append((d, f"rule:{x1 - x0:.1f}"))
        self.top = min(self.top, y0)
        self.bottom = max(self.bottom, y1)

    def space(self, w):
        self.x += w

    def art(self) -> Art:
        return Art(self.glyphs, self.x, -self.top, self.bottom)


def _width(s: str, k: float) -> float:
    return sum(_glyph(ch)["width"] for ch in s) * k


def number_spec(v, digits: int = 2, fractions: bool = True, max_den: int = 12):
    """What a number shows as: ("plain", "−12.5") or ("frac", negative, "3", "4")."""
    q = as_fraction(v, max_den) if fractions else None
    if q is not None:
        if q.denominator == 1:
            return ("plain", str(q.numerator))
        return ("frac", q < 0, str(abs(q.numerator)), str(q.denominator))
    f = float(v)
    if abs(f - round(f)) < 0.5 * 10 ** -digits:
        return ("plain", str(int(round(f))))
    s = f"{f:.{digits}f}"
    if "." in s:
        s = s.rstrip("0").rstrip(".")
    if s in ("-0", ""):
        s = "0"
    return ("plain", s)


def _put_number(b: _Builder, spec):
    if spec[0] == "plain":
        b.chars(spec[1].replace("−", "-"))
        return
    _, neg, p, q = spec
    if neg:
        b.chars("-")
        b.space(0.6)
    wn, wd = _width(p, _SCRIPT), _width(q, _SCRIPT)
    w = max(wn, wd) + 1.6
    x0 = b.x
    asc = _glyph("0")["baseline"] * _SCRIPT
    b.x = x0 + (w - wn) / 2
    b.chars(p, _SCRIPT, -(_AXIS + _RULE / 2 + _GAP))
    b.x = x0 + (w - wd) / 2
    b.chars(q, _SCRIPT, -_AXIS + _RULE / 2 + _GAP + asc)
    b.rule(x0 + 0.3, x0 + w - 0.3, -_AXIS - _RULE / 2, -_AXIS + _RULE / 2)
    b.x = x0 + w


def number_art(spec) -> Art:
    key = ("n", spec)
    a = _ARTS.get(key)
    if a is None:
        b = _Builder()
        _put_number(b, spec)
        a = _ARTS[key] = b.art()
    return a


def tex_art(s: str) -> Art:
    key = ("t", s)
    a = _ARTS.get(key)
    if a is None:
        b = _Builder()
        src = s if "$" in s else f"${s}$"
        b.put(render(src, 10.0))
        a = _ARTS[key] = b.art()
    return a


_OPS = {"+": ("+", _BIN), "-": ("-", _BIN), "*": (r"\cdot", _BIN), "x": (r"\times", _BIN), "=": ("=", _REL),
        "(": ("(", 0.0), ")": (")", 0.0)}


def expr_art(tokens, digits: int = 2) -> Art:
    """Arithmetic from tokens: numbers, operators ``"+" "-" "*" (·) "x" (×) "=" "(" ")"``, or ``("tex", s)``.
    A negative number after an operator is wrapped in parentheses."""
    key = ("e", tuple(t if isinstance(t, (str, tuple)) else ("v", float(t), str(t)) for t in tokens), digits)
    a = _ARTS.get(key)
    if a is not None:
        return a
    b = _Builder()
    prev = None
    for tok in tokens:
        if isinstance(tok, str) and tok in _OPS:
            src, sp = _OPS[tok]
            if tok == "-" and prev is None:
                b.put(_glyph("-"))
            else:
                b.space(sp if tok not in "()" else 0.0)
                b.put(_glyph(src))
                b.space(sp if tok not in "()" else 0.0)
            prev = tok
            continue
        if isinstance(tok, tuple) and tok[0] == "tex":
            b.put(render(tok[1] if "$" in tok[1] else f"${tok[1]}$", 10.0))
            prev = "x"
            continue
        spec = number_spec(tok, digits)
        neg = (spec[0] == "plain" and spec[1].startswith("-")) or (spec[0] == "frac" and spec[1])
        wrap = neg and prev is not None and prev not in ("(", "=")
        if wrap:
            b.put(_glyph("("))
        _put_number(b, spec)
        if wrap:
            b.put(_glyph(")"))
        prev = "n"
    a = _ARTS[key] = b.art()
    return a


class Painter:
    """Collects art placed during one drawing and sends it as one path per (colour, opacity); while captured for
    a morph, every glyph goes alone with what identifies it (so morphs pair glyphs)."""

    def __init__(self):
        self.capturing = getattr(_draw.session(), "kind", "") == "capture"
        self.buckets: dict = {}
        self.box = None

    def place(self, art: Art, x: float, y: float, size: float, color: str, opacity: float = 100.0,
              anchor: str = "center", tag=None):
        """``art`` with its baseline at y, ``anchor``ed at x (left | center | right), at ``size``."""
        if opacity <= 0.5 or not art.glyphs:
            return
        k = size / 10.0
        w = art.w * k
        x0 = {"left": x, "center": x - w / 2, "right": x - w}[anchor]
        bb = (x0, y - art.asc * k, x0 + w, y + art.desc * k)
        self.box = bb if self.box is None else (min(self.box[0], bb[0]), min(self.box[1], bb[1]),
                                                 max(self.box[2], bb[2]), max(self.box[3], bb[3]))
        op = None if opacity >= 99.5 else round(float(opacity), 1)
        if self.capturing:
            ses = _draw.session()
            group = ses.next_group()
            for i, (d, gid) in enumerate(art.glyphs):
                ap = {"fill": color, "stroke": None}
                if op is not None:
                    ap["opacity"] = op
                ses.queue("path.create", d=xform(d, k, 0, 0, k, x0, y), closed=True, appearance=ap,
                          _meta={"glyph": gid, "tag": tag, "group": group, "index": i, "size": size})
            return
        self.buckets.setdefault((color, op), []).append(xform(art.d, k, 0, 0, k, x0, y))

    def flush(self):
        if self.capturing or not self.buckets:
            self.buckets = {}
            return
        if self.box is not None:
            _check.add(_check.Item("text", self.box, _draw._origin(), label="matrix", size=10.0))
        for (color, op), ds in self.buckets.items():
            ap = {"fill": color, "stroke": None}
            if op is not None:
                ap["opacity"] = op
            _draw.session().queue("path.create", d=" ".join(ds), closed=True, appearance=ap)
        self.buckets = {}


def fraction_of(v):
    """An exact value for arithmetic: Fraction for ints / Fractions / floats that are small fractions, else float."""
    if isinstance(v, (int, np.integer, Fraction)):
        return Fraction(v)
    q = as_fraction(v)
    return q if q is not None else float(v)
