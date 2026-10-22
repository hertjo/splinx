"""Labels redrawn every frame, cheaply: LaTeX typeset once (memoised by splinx.tex), placed as one outline path per
colour. While a drawing is captured for a morph the ordinary ``sx.tex`` is used, so glyphs keep what pairs them."""
from __future__ import annotations

from .. import check as _check
from .. import draw as _draw
from ..tex import render, xform

__all__: list = []


def capturing() -> bool:
    return getattr(_draw.session(), "kind", "") == "capture"


def box(s: str, size: float) -> dict:
    """``{"w", "ascent", "descent"}`` of the label at ``size`` (pt)."""
    t = render(s, 10.0)
    k = size / 10.0
    return {"w": t["width"] * k, "ascent": t["baseline"] * k, "descent": (t["height"] - t["baseline"]) * k}


def label(s: str, x: float, y: float, size: float, color: str, anchor: str = "left", opacity=None,
          scale: float = 1.0, valign: str = "baseline") -> float:
    """LaTeX ``s`` with its baseline (``valign="middle"``: its middle) at (x, y) (``anchor`` left | center |
    right); returns the width."""
    if capturing() and opacity is None and scale == 1.0:
        return _draw.tex(s, x, y, size, color, anchor=anchor, valign=valign)
    t = render(s, 10.0)
    k = size * scale / 10.0
    w = t["width"] * k
    tx = {"left": x, "center": x - w / 2, "right": x - w}[anchor]
    top = y - t["baseline"] * k if valign == "baseline" else y - t["height"] * k / 2
    d = " ".join(xform(dd, k, 0, 0, k, tx, top) for dd, _ in t["paths"])
    if d:
        _check.add(_check.Item("text", (tx, top, tx + w, top + t["height"] * k), _draw._origin(), label=s,
                               size=size * scale))
        ap = {"fill": color, "stroke": None}
        if opacity is not None:
            ap["opacity"] = opacity
        _draw.session().queue("path.create", d=d, closed=True, appearance=ap)
    return w
