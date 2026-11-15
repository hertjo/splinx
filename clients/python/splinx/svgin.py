"""Vector art from SVG files, read as drawings that can be placed, scaled and animated.

Use this module to bring a logo, an icon or a diagram made elsewhere into a figure or an animation. The file is read
by the engine's SVG import on a headless engine of the package's own (the same as for the booleans of
:mod:`splinx.geo`); its shapes are kept as paths with their fill, stroke, width and opacity (a gradient as its first
colour; clipping masks and effects are not kept). The result is a drawing function like any other, so the
placement helpers of :mod:`splinx.layout` and the transitions of :mod:`splinx.anim` apply to it.

    logo = sx.svg("logo.svg", 20, 20, w=120)      # a drawing function: placed, scaled to 120 pt wide
    sx.play(sx.Write(logo))
"""
from __future__ import annotations

import hashlib
import os
import tempfile

from . import draw as _draw
from .geo.booleans import _engine, _node_d

__all__ = ["svg"]

_CACHE: dict = {}


def _hex(paint) -> str | None:
    if not paint:
        return None
    c = paint.get("color")
    if c is None:
        stops = paint.get("stops") or (paint.get("gradient") or {}).get("stops") or []
        c = stops[0].get("color") if stops else None
    if not c or c.get("model", "rgb") != "rgb":
        return "#808080" if c else None
    return "#" + "".join(f"{round(max(0.0, min(1.0, float(c.get(k, 0)))) * 255):02X}" for k in ("r", "g", "b"))


def _shapes(node, opacity, out):
    op = opacity * float(node.get("opacity", 1.0))
    if not node.get("visible", True):
        return
    kind = node.get("kind", {})
    if "path" in kind:
        fill = stroke = None
        width = 1.0
        for it in node.get("appearance", {}).get("items", []):
            if it.get("visible") is False:
                continue
            if it.get("kind") == "fill" and fill is None:
                fill = _hex(it.get("paint"))
            elif it.get("kind") == "stroke" and stroke is None:
                stroke, width = _hex(it.get("paint")), float(it.get("width", 1.0))
        d = _node_d(node)
        if d and (fill or stroke):
            out.append((d, fill, stroke, width, op))
        return
    for c in kind.get("children", []):
        _shapes(c, op, out)


def _read(source: str):
    """``(shapes, (x0, y0, x1, y1))`` of an SVG file or SVG text."""
    text = source.lstrip().startswith("<")
    if text:
        key = hashlib.sha1(source.encode()).hexdigest()
    else:
        st = os.stat(source)
        key = (os.path.abspath(source), st.st_mtime_ns, st.st_size)
    if key in _CACHE:
        return _CACHE[key]
    s = _engine()
    tmp = None
    try:
        if text:
            fd, tmp = tempfile.mkstemp(suffix=".svg")
            with os.fdopen(fd, "w") as f:
                f.write(source)
        r = s.ex("file.open", path=tmp or os.path.abspath(source))
        try:
            doc = s.ex("document.json")
        finally:
            s.ex("file.close", index=r["index"])
    finally:
        if tmp:
            os.unlink(tmp)
    shapes = []
    for layer in doc.get("layers", []):
        _shapes(layer, 1.0, shapes)
    ab = (doc.get("artboards") or [{}])[0].get("rect") or {}
    box = (ab.get("x0", 0.0), ab.get("y0", 0.0), ab.get("x1", 100.0), ab.get("y1", 100.0))
    _CACHE[key] = (shapes, box)
    return shapes, box


def svg(source: str, x: float = 0.0, y: float = 0.0, w: float | None = None, h: float | None = None):
    """Return a drawing function of an SVG file or SVG text, with its top-left corner at ``(x, y)``.

    ``source`` is a file path or SVG text. It is scaled to ``w`` by ``h`` pt; with only one of them given it keeps
    its proportions, and with neither it keeps its own size in pt."""
    shapes, (x0, y0, x1, y1) = _read(source)
    bw, bh = max(x1 - x0, 1e-9), max(y1 - y0, 1e-9)
    kx = w / bw if w is not None else (h / bh if h is not None else 1.0)
    ky = h / bh if h is not None else kx
    from .tex import xform

    def draw():
        for d, fill, stroke, width, op in shapes:
            look = {"fill": fill, "stroke": stroke, "width": width * (kx * ky) ** 0.5}
            if op < 1:
                look["opacity"] = round(op * 100, 2)
            _draw.session().queue("path.create", d=xform(d, kx, 0, 0, ky, x - x0 * kx, y - y0 * ky),
                                  closed=False, appearance=_draw._look(**look))
    draw.__name__ = "svg"
    return draw
