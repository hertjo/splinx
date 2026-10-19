"""Annotations for explainers: braces with labels, boxes around things, and parts of LaTeX labels.

    eq = lambda: sx.tex(r"$a^2 + b^2 = c^2$", 150, 80, 28, anchor="center", colors={"c^2": "#0500b5"})
    sx.brace(sx.part(eq, "c^2"), "bottom", r"hypotenuse$^2$")     # a brace under one term, with a label
    sx.surround(eq, pad=4)                                         # a box around the whole

A *target* is a box ``(x0, y0, x1, y1)`` in pt, a :class:`~splinx.morph.Drawing` or a drawing function (measured
by capturing it, nothing drawn).
"""
from __future__ import annotations

import numpy as np

from . import draw as _draw
from .anim.morphs import Drawing, capture

__all__ = ["brace", "surround", "part", "bbox", "underline", "cross", "backdrop"]


def bbox(target) -> tuple:
    """The box ``(x0, y0, x1, y1)`` of a target (see the module docs)."""
    if isinstance(target, (tuple, list, np.ndarray)) and len(target) == 4 and np.isscalar(target[0]):
        return tuple(float(v) for v in target)
    return capture(target).bbox()


def part(obj, name) -> Drawing:
    """The glyphs of a LaTeX label that carry ``name``: a ``\\morphid{name}{…}`` tag or a part given in
    ``sx.tex(..., colors={name: …})``. An empty Drawing when there are none."""
    d = capture(obj)
    return Drawing([it for it in d.items if it.meta.get("tag") == name])


def _brace_points(length: float, depth: float, n: int = 24) -> np.ndarray:
    """A horizontal curly brace from (0, 0) to (length, 0), its tip at (length / 2, depth), as a polyline."""
    r = min(depth / 2, length / 4)
    h = depth / 2
    q = np.linspace(0, np.pi / 2, n)
    # left end: a quarter turn down to the middle level
    a = np.c_[r - r * np.cos(q), h * np.sin(q)]
    # into the tip: a quarter turn from the middle level down to the tip
    b = np.c_[length / 2 - r + r * np.sin(q), h + h * (1 - np.cos(q))]
    left = np.r_[a, b]
    right = np.c_[length - left[::-1, 0], left[::-1, 1]]
    return np.r_[left, right[1:]]


def brace(target, side: str = "bottom", label: str | None = None, size: float = 9.0, color: str = _draw.INK,
          gap: float = 2.5, depth: float | None = None, width: float = 0.9, label_gap: float = 3.0) -> tuple:
    """A curly brace along one ``side`` of a target (``"bottom"``, ``"top"``, ``"left"``, ``"right"``), ``gap``
    pt from it, ``depth`` pt deep (default from its length), its tip pointing away; ``label`` (LaTeX) beyond the
    tip. Returns the tip (x, y)."""
    x0, y0, x1, y1 = bbox(target)
    horizontal = side in ("bottom", "top")
    if not horizontal and side not in ("left", "right"):
        raise ValueError(f"side must be bottom, top, left or right, not {side!r}")
    length = (x1 - x0) if horizontal else (y1 - y0)
    if length <= 0:
        return ((x0 + x1) / 2, (y0 + y1) / 2)
    depth = depth if depth is not None else float(np.clip(0.12 * length, 4.0, 9.0))
    P = _brace_points(length, depth)
    if side == "bottom":
        pts, tip = np.c_[x0 + P[:, 0], y1 + gap + P[:, 1]], (x0 + length / 2, y1 + gap + depth)
    elif side == "top":
        pts, tip = np.c_[x0 + P[:, 0], y0 - gap - P[:, 1]], (x0 + length / 2, y0 - gap - depth)
    elif side == "right":
        pts, tip = np.c_[x1 + gap + P[:, 1], y0 + P[:, 0]], (x1 + gap + depth, y0 + length / 2)
    else:
        pts, tip = np.c_[x0 - gap - P[:, 1], y0 + P[:, 0]], (x0 - gap - depth, y0 + length / 2)
    _draw.poly(pts, stroke=color, width=width, fill=None, cap="round")
    if label:
        tx, ty = tip
        if side == "bottom":
            _draw.tex(label, tx, ty + label_gap, size, color, anchor="center", valign="top")
        elif side == "top":
            _draw.tex(label, tx, ty - label_gap, size, color, anchor="center", valign="bottom")
        elif side == "right":
            _draw.tex(label, tx + label_gap, ty, size, color, anchor="left", valign="middle")
        else:
            _draw.tex(label, tx - label_gap, ty, size, color, anchor="right", valign="middle")
    return tip


def surround(target, pad: float = 3.0, color: str = "#F2A03D", width: float = 1.2, radius: float = 3.0,
             fill: str | None = None, opacity: float | None = None):
    """A rounded box ``pad`` pt around a target (a highlight)."""
    x0, y0, x1, y1 = bbox(target)
    return _draw.rect(x0 - pad, y0 - pad, x1 - x0 + 2 * pad, y1 - y0 + 2 * pad, radius=radius, fill=fill,
                      stroke=color, width=width, opacity=opacity)


def underline(target, gap: float = 2.0, color: str = "#F2A03D", width: float = 1.4, over: float = 1.0):
    """A line ``gap`` pt under a target, reaching ``over`` pt past its ends."""
    x0, y0, x1, y1 = bbox(target)
    return _draw.poly([(x0 - over, y1 + gap), (x1 + over, y1 + gap)], stroke=color, width=width, cap="round")


def cross(target, color: str = "#D64545", width: float = 1.8, pad: float = 2.0):
    """A cross over a target (struck out)."""
    x0, y0, x1, y1 = bbox(target)
    x0, y0, x1, y1 = x0 - pad, y0 - pad, x1 + pad, y1 + pad
    return _draw.multi([[(x0, y0), (x1, y1)], [(x0, y1), (x1, y0)]], stroke=color, width=width, cap="round")


def backdrop(target, pad: float = 3.0, color: str = "#FFFFFF", opacity: float = 85.0, radius: float = 2.0):
    """A filled box behind a target (draw it first), so it reads over busy art."""
    x0, y0, x1, y1 = bbox(target)
    return _draw.rect(x0 - pad, y0 - pad, x1 - x0 + 2 * pad, y1 - y0 + 2 * pad, radius=radius, fill=color,
                      stroke=None, opacity=opacity)
