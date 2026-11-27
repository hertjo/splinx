"""Text in ordinary fonts, laid out by the engine and drawn as glyph outlines that animate like LaTeX.

Use this module for titles, captions and labels that are words rather than mathematics. Any installed or bundled font
family can be used, with weight, italic, size and tracking; the engine's own type engine does the shaping, kerning,
ligatures and fallback fonts for missing glyphs. Because the result is glyph outlines, it animates as the LaTeX
labels of :mod:`splinx.tex` do (``sx.Write``, ``sx.Transform`` glyph by glyph, ``sx.FadeIn(…, lag=…)``).

    w = sx.text("Gradient flow", 20, 40, 18, font="Inter", weight="semibold")      # → width; y is the baseline
    b = sx.textbox("Gradient flow", 18, font="Inter")                              # {w, h, ascent, descent}
    sx.fonts()                                                                     # the families there are
    sx.add_font("fonts/PressStart2P.ttf")                                          # a font file (or folder) → its families

The layout comes from a headless engine of its own (started on first use, also in the app's Script panel, where
the drawing then goes to the app) and is cached per string, font and style at a reference size, so drawing the same
label every frame costs a path transform. Metrics are the font's: ``ascent`` / ``descent`` are its line metrics
(the same for every string), ``w`` is the advance width. Missing families fall back to the engine's default (see
:func:`fonts`); a weight a family lacks takes its nearest one.
"""
from __future__ import annotations

import hashlib
import os
import re

import numpy as np

from . import check as _check
from .client import _origin
from .tex import xform

__all__ = ["text", "textbox", "textw", "fonts", "add_font"]

DEFAULT_FONT = "Inter"
_REF = 10.0  # laid out at this size, scaled to the size asked for (outlines scale exactly)

_WEIGHTS = {"thin": 100, "hairline": 100, "extralight": 200, "ultralight": 200, "light": 300, "regular": 400,
            "normal": 400, "book": 400, "roman": 400, "medium": 500, "semibold": 600, "demibold": 600, "bold": 700,
            "extrabold": 800, "ultrabold": 800, "heavy": 900, "black": 900}
_NAMES = {100: "Thin", 200: "ExtraLight", 300: "Light", 400: "Regular", 500: "Medium", 600: "SemiBold", 700: "Bold",
          800: "ExtraBold", 900: "Black"}

_ENGINE: dict = {}
_LAYOUTS: dict = {}
_STYLES: dict = {}
_ADDED: dict = {}  # font files and folders added with add_font: absolute path → families (a new engine loads them again)
_FONT_FILES = (".ttf", ".otf", ".ttc", ".otc")


def _engine():
    """The headless engine laying text out (one per process: a forked worker starts its own)."""
    pid = os.getpid()
    s = _ENGINE.get(pid)
    if s is None:
        from .client import Session
        s = Session()
        s.sources = False
        _ENGINE.clear()
        _ENGINE[pid] = s
        for path in list(_ADDED):
            try:
                s.ex("text.addFont", path=path)
            except Exception:  # the file has gone since: text in it falls back, as for any missing family
                pass
    return s


def add_font(path) -> list:
    """Make a font file (.ttf, .otf, .ttc) or a folder of them usable by :func:`text`, for this process: returns
    the family names it holds, to pass as ``font=``. Nothing is installed on the system."""
    full = os.path.abspath(os.path.expanduser(os.fspath(path)))
    if full not in _ADDED:
        _ADDED[full] = list(_engine().ex("text.addFont", path=full).get("families", []))
        _STYLES.clear()
    return list(_ADDED[full])


def _family(font) -> str:
    """``font`` as a family name: a path to a font file is added and stands for its first family."""
    if font is None:
        return DEFAULT_FONT
    if isinstance(font, os.PathLike) or (str(font).lower().endswith(_FONT_FILES) and os.path.isfile(
            os.path.expanduser(str(font)))):
        families = add_font(font)
        if not families:
            raise ValueError(f"font: no font in {os.fspath(font)!r}")
        return families[0]
    return str(font)


def _weight(w) -> int:
    if isinstance(w, (int, float)) and not isinstance(w, bool):
        return int(min(900, max(100, round(w / 100) * 100)))
    key = str(w or "regular").lower().replace(" ", "").replace("-", "").replace("_", "")
    if key not in _WEIGHTS:
        raise ValueError(f"weight: 100–900 or one of {', '.join(sorted(set(_WEIGHTS)))}, not {w!r}")
    return _WEIGHTS[key]


def _style_weight(name: str) -> tuple:
    """(weight, italic) of a style name such as "SemiBold Italic"."""
    key = name.lower().replace(" ", "").replace("-", "")
    italic = "italic" in key or "oblique" in key
    key = key.replace("italic", "").replace("oblique", "")
    if key.endswith("it") and key[:-2] in _WEIGHTS:
        italic, key = True, key[:-2]
    return _WEIGHTS.get(key or "regular", 400), italic


def fonts(family: str | None = None):
    """List the font families text can use (bundled, added and installed), or one family's styles."""
    s = _engine()
    if family is None:
        return list(s.ex("text.fontList").get("families", []))
    return list(s.ex("text.fontList", family=family).get("styles", []))


def _style(font: str, weight, italic: bool, style: str | None) -> str:
    """The family's style closest to ``weight`` / ``italic`` (``style``: that exact style name)."""
    if style:
        return style
    want = _weight(weight)
    key = (font, want, bool(italic))
    if key in _STYLES:
        return _STYLES[key]
    try:
        styles = fonts(font)
    except Exception:  # an unknown family: the engine falls back; name the style we want
        styles = []
    best = None
    if styles:
        best = min(styles, key=lambda n: (_style_weight(n)[1] != bool(italic), abs(_style_weight(n)[0] - want)))
    if best is None:
        best = _NAMES[want] + (" Italic" if italic else "")
        if want == 400 and italic:
            best = "Italic"
    _STYLES[key] = best
    return best


def _layout(s: str, font: str, style: str, tracking: float, features) -> dict:
    """Glyph outlines of ``s`` at the reference size, origin at the start of the first baseline: {"paths": [(d,
    glyph id)], "w", "ascent", "descent", "lines"}."""
    key = (s, font, style, float(tracking), tuple(features or ()))
    hit = _LAYOUTS.get(key)
    if hit is not None:
        return hit
    eng = _engine()
    doc = eng.ex("file.new", width=100, height=100)
    try:
        # a text's bounds end at its last glyph, so spaces at a line's end would measure 0: set them as no-break
        # spaces (same advance) and they count, as they do when captions are set word by word
        measured = "\n".join(re.sub(r" +$", lambda m: "\u00a0" * len(m.group()), ln) for ln in s.split("\n"))
        t = eng.ex("text.create", x=0, y=0, text=measured, font=font, style=style, size=_REF)["id"]
        if tracking or features:
            extra = {"tracking": float(tracking)} if tracking else {}
            if features:
                extra["features"] = list(features)
            eng.ex("text.setStyle", id=t, **extra)
        b = eng.ex("document.node", id=t, summary=True).get("bounds") or {}
        paths = []
        if s.strip():
            eng.ex("select.set", ids=[t])
            ids = eng.ex("type.createOutlines").get("ids", [])
            for gid in ids:
                node = eng.ex("document.node", id=gid)
                for child in node.get("kind", {}).get("children", []):
                    subs = _subpaths(child)
                    if subs:
                        paths.append(subs)
    finally:
        eng.ex("file.close", index=doc["index"])
    top, height = float(b.get("y", -0.97 * _REF)), float(b.get("height", 1.21 * _REF))
    lines = s.count("\n") + 1
    out = {"w": float(b.get("width", 0.0)), "ascent": -top, "descent": top + height, "h": height, "lines": lines,
           "paths": [(_d(subs), _glyph_id(subs, font, style)) for subs in paths]}
    if len(_LAYOUTS) > 4096:
        _LAYOUTS.clear()
    _LAYOUTS[key] = out
    return out


def _subpaths(node) -> list:
    """A glyph's outline from its object JSON (a path, or a compound path's children) at full precision: a list of
    (points (n, 2) as M, then C triples, closed)."""
    kind = node.get("kind", {})
    if "path" not in kind:
        return [sp for c in kind.get("children", []) for sp in _subpaths(c)]
    out = []
    for sp in kind["path"].get("subpaths", []):
        A = sp.get("anchors", [])
        if not A:
            continue
        pts = [A[0]["p"]]
        pairs = list(zip(A, A[1:])) + ([(A[-1], A[0])] if sp.get("closed") else [])
        for a, b in pairs:
            pts += [a.get("out", a["p"]), b.get("in", b["p"]), b["p"]]
        out.append((np.asarray(pts, float), bool(sp.get("closed"))))
    return out


def _d(subs) -> str:
    parts = []
    for P, closed in subs:
        seg = [f"M{P[0, 0]:.4f},{P[0, 1]:.4f}"]
        for i in range(1, len(P) - 2, 3):
            (a, b), (c, e), (f, g) = P[i], P[i + 1], P[i + 2]
            seg.append(f"C{a:.4f},{b:.4f} {c:.4f},{e:.4f} {f:.4f},{g:.4f}")
        if closed:
            seg.append("Z")
        parts.append(" ".join(seg))
    return " ".join(parts)


def _glyph_id(subs, font: str, style: str) -> str:
    """The same id for the same glyph wherever it stands: its outline relative to its first point (computed at full
    precision, so rounding doesn't depend on where the glyph sits), with the font."""
    o = subs[0][0][0]
    rel = np.concatenate([P - o for P, _ in subs])
    key = f"{font}/{style}|{[len(P) for P, _ in subs]}|" + ",".join(f"{v:.2f}" for v in rel.ravel() + 0.0)
    return "font:" + hashlib.sha1(key.encode()).hexdigest()[:12]


def _tags(L, s: str, parts, font, style, tracking, features) -> list:
    """A tag per glyph of the layout ``L`` of ``s``: for each ``(part, tag)`` (longer parts first), the glyphs of
    every occurrence of the part, found as the part's own run of glyph ids (laid out alone: the ids don't depend on
    where a glyph stands, so this holds across kerning and lines); untagged glyphs get None."""
    ids = [gid for _, gid in L["paths"]]
    tags: list = [None] * len(ids)
    for part, tag in sorted(parts, key=lambda pt: -len(pt[0])):
        if not part or part not in s:
            continue
        run = [gid for _, gid in _layout(part, font, style, tracking, features)["paths"]]
        n, i = len(run), 0
        while n and i + n <= len(ids):
            if ids[i:i + n] == run and all(t is None for t in tags[i:i + n]):
                tags[i:i + n] = [tag] * n
                i += n
            else:
                i += 1
    return tags


def _cited(s, x, y, size, color, anchor, valign, font, weight, italic, style, tracking, features, bg, opacity) -> float:
    """:func:`text` with citations (``sx.cite`` markers) set as the bibliography's style gives them: in line, or
    raised at 60 % of the size."""
    from .bib import resolve
    pieces = resolve(s)
    if not any(raised for _, raised in pieces):
        return text("".join(t for t, _ in pieces), x, y, size, color, anchor, valign, font, weight, italic, style,
                    tracking, features, bg, opacity=opacity)
    kw = dict(font=font, weight=weight, italic=italic, style=style, tracking=tracking, features=features)
    sup = 0.6 * size
    widths = [textw(t, sup if raised else size, **kw) for t, raised in pieces]
    total = sum(widths)
    box = textbox("".join(t for t, _ in pieces), size, **kw)
    left = {"left": x, "center": x - total / 2, "right": x - total}.get(anchor, x)
    base = {"baseline": y, "top": y + box["ascent"], "middle": y + box["ascent"] - box["h"] / 2,
            "bottom": y + box["ascent"] - box["h"]}.get(valign, y)
    if bg:
        from . import draw as _draw
        _draw.rect(left - 1.5, base - box["ascent"] - 1.0, total + 3, box["h"] + 2.0, fill=bg, stroke=None)
    for (t, raised), w in zip(pieces, widths):
        if t:
            text(t, left, base - (0.38 * size if raised else 0.0), sup if raised else size, color, "left", "baseline",
                 opacity=opacity, **kw)
        left += w
    return total


def textbox(s, size, font: str | None = None, weight="regular", italic: bool = False, style: str | None = None,
            tracking: float = 0.0, features=None) -> dict:
    """Return the box that ``text(s, …, size)`` will occupy, so text can be measured before it is placed.

    The box is ``{"w", "h", "ascent", "descent"}`` in pt (ascent: the font's ascender above the baseline, descent
    below it; several lines: down to the last line's descender)."""
    if "{cite:" in str(s):
        from .bib import resolve
        s = "".join(t for t, _ in resolve(str(s)))
    font = _family(font)
    L = _layout(str(s), font, _style(font, weight, italic, style), tracking, features)
    k = size / _REF
    return {"w": L["w"] * k, "h": L["h"] * k, "ascent": L["ascent"] * k, "descent": L["descent"] * k}


def textw(s, size, **kw) -> float:
    """Return the advance width of ``text(s, …, size, **kw)`` in pt."""
    return textbox(s, size, **kw)["w"]


def text(s, x, y, size=12.0, color=None, anchor="left", valign="baseline", font: str | None = None, weight="regular",
         italic: bool = False, style: str | None = None, tracking: float = 0.0, features=None, bg=None, maxw=None,
         min_size=None, opacity=None, colors=None) -> float:
    """Draw text in a font at ``(x, y)`` and return its width.

    ``font``: a family (default Inter, bundled; any installed one,
    see :func:`fonts`) or the path of a font file (see :func:`add_font`),
    ``weight`` "thin" … "black" or 100–900 (the family's nearest), ``italic``, or ``style``: an
    exact style name. ``tracking`` in 1/1000 em; ``features``: OpenType features (``["smcp", "-liga"]``).
    ``anchor``: left | center | right at x; ``valign``: baseline (default) | top | middle | bottom at y. ``maxw``:
    shrink to fit (down to ``min_size``, default 60 %). ``bg``: a plate behind it. ``"\\n"`` starts a new line.
    ``colors={"word": "#1EAAF3"}``: every occurrence of those parts in its colour (a part is also a tag for
    morphs and :func:`splinx.annotate.part`, as in :func:`splinx.draw.tex`).

    Drawn as one compound path of glyph outlines (in a transition: one shape per glyph, so ``sx.Write`` traces
    them and ``sx.Transform`` pairs the same glyphs between two texts)."""
    from . import draw as _draw

    color = color or _draw.INK
    s = str(s)
    if "{cite:" in s:
        return _cited(s, x, y, size, color, anchor, valign, font, weight, italic, style, tracking, features, bg, opacity)
    font = _family(font)
    st = _style(font, weight, italic, style)
    L = _layout(s, font, st, tracking, features)
    if maxw and L["w"] * size / _REF > maxw:
        size = max(min_size if min_size is not None else 0.6 * size, maxw / max(L["w"], 1e-9) * _REF)
    k = size / _REF
    w = L["w"] * k
    if anchor not in ("left", "center", "right"):
        raise ValueError(f"anchor: left, center or right, not {anchor!r}")
    if valign not in ("baseline", "top", "middle", "bottom"):
        raise ValueError(f"valign: baseline, top, middle or bottom, not {valign!r}")
    tx = {"left": x, "center": x - w / 2, "right": x - w}[anchor]
    asc, h = L["ascent"] * k, L["h"] * k
    base = {"baseline": y, "top": y + asc, "middle": y + asc - h / 2, "bottom": y + asc - h}[valign]
    top = base - asc
    if bg:
        _draw.rect(tx - 1.5, top - 1.0, w + 3, h + 2.0, fill=bg, stroke=None)
    _check.add(_check.Item("text", (tx, top, tx + w, top + h), _origin(), label=s, size=size, backed=bool(bg)))
    ses = _draw.session()
    ap = {"fill": color, "stroke": None}
    if opacity is not None:
        ap["opacity"] = opacity
    capturing = getattr(ses, "kind", "") == "capture"
    hints = list(getattr(ses, "hints", []) or []) if capturing else []
    parts = hints + [(p, p) for p in (colors or {})]
    tags = _tags(L, s, parts, font, st, tracking, features) if parts else [None] * len(L["paths"])
    hint_parts = {t: p for p, t in hints}

    def ink(tag):
        if not colors or tag is None:
            return color
        return colors.get(tag) or colors.get(hint_parts.get(tag), color)
    if capturing:
        group = ses.next_group()
        for i, ((d, gid), tag) in enumerate(zip(L["paths"], tags)):
            ses.queue("path.create", d=xform(d, k, 0, 0, k, tx, base), closed=True, appearance={**ap, "fill": ink(tag)},
                      _meta={"glyph": gid, "tag": tag, "group": group, "index": i, "size": size})
        return w
    if colors and L["paths"]:
        by: dict = {}
        for (dd, _), tag in zip(L["paths"], tags):
            by.setdefault(ink(tag), []).append(xform(dd, k, 0, 0, k, tx, base))
        tag = _draw._label_tag(s, size, pieces=len(by) > 1)
        for col, ds in by.items():
            ses.queue("path.create", d=" ".join(ds), closed=True, appearance={**ap, "fill": col}, label=tag)
        return w
    if L["paths"]:
        d = " ".join(xform(dd, k, 0, 0, k, tx, base) for dd, _ in L["paths"])
        ses.queue("path.create", d=d, closed=True, appearance=ap, label=_draw._label_tag(s, size))
    return w
