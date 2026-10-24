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

__all__ = ["brace", "Brace", "BraceBetweenPoints", "surround", "part", "bbox", "underline", "cross", "backdrop"]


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


def _taper(P: np.ndarray, width: float) -> np.ndarray:
    """A brace's centre line ``P`` as a filled outline: thin at the ends and the tip, ``width`` thick in the middle of
    each arm (the drawn look of a curly brace)."""
    seg = np.hypot(*np.diff(P, axis=0).T)
    s = np.r_[0, np.cumsum(seg)]
    half = s[-1] / 2
    frac = np.where(s <= half, s / half, (s[-1] - s) / half)        # 0 at the ends, 1 at the tip
    t = width * np.sin(np.pi * np.clip(frac, 0, 1)) ** 0.7           # fine points at the ends
    t[np.argmax(frac)] = width * 0.12                               # and a sharp tip
    d = np.gradient(P, axis=0)
    n = np.c_[-d[:, 1], d[:, 0]] / np.maximum(np.hypot(*d.T), 1e-12)[:, None]
    return np.r_[P + n * t[:, None] / 2, (P - n * t[:, None] / 2)[::-1]]


_SIDES = {"bottom": (0.0, 1.0), "top": (0.0, -1.0), "right": (1.0, 0.0), "left": (-1.0, 0.0)}


class Brace:
    """A curly brace along one ``side`` of a target (``"bottom"``, ``"top"``, ``"left"``, ``"right"``), ``gap`` pt
    from it, ``depth`` pt deep (default from its length), its tip pointing away, as a drawing function (measured when
    drawn, so it follows a target that moves). ``label``: LaTeX beyond the tip, or ``text``: plain text (``font=``);
    ``label_color`` (default ``color``). ``style="taper"`` (default): a filled brace, ``width`` pt thick at its
    thickest; ``"line"``: a stroke ``width`` pt wide.

    ``B()`` draws both, ``B.brace`` / ``B.label`` one of them (the same functions each time, so they can be
    animated and removed: ``sx.play(sx.Create(B.brace)); sx.play(sx.Write(B.label))``), :meth:`tip` where it
    points, :meth:`with_label` a copy with another label (``sx.Transform(B.label, B.with_label("$y$").label)``)."""

    def __init__(self, target, side: str = "bottom", label: str | None = None, text: str | None = None,
                 size: float = 9.0, color: str | None = None, gap: float = 2.5, depth: float | None = None,
                 width: float = 0.9, label_gap: float = 3.0, label_color: str | None = None, font: str | None = None,
                 style: str = "taper"):
        if side not in _SIDES:
            raise ValueError(f"side must be bottom, top, left or right, not {side!r}")
        if style not in ("taper", "line"):
            raise ValueError(f"style must be 'taper' or 'line', not {style!r}")
        self.target, self.side, self.label_tex, self.text = target, side, label, text
        self.size, self.color, self.gap, self.depth, self.width = size, color, gap, depth, width
        self.label_gap, self.label_color, self.font, self.style = label_gap, label_color, font, style
        self.__name__ = "Brace"
        self._bind()

    def _bind(self):
        # one function object each, so a timeline recognises them (sx.Transform, sx.remove)
        self.brace, self.label = self._brace, self._label

    def _ends(self):
        """The brace's start and end (the tip points to the right of start → end, in page coordinates) and its
        unit normal, away from what it marks."""
        x0, y0, x1, y1 = bbox(self.target)
        nx, ny = _SIDES[self.side]
        if self.side == "bottom":
            a, b = (x0, y1 + self.gap), (x1, y1 + self.gap)
        elif self.side == "top":
            a, b = (x1, y0 - self.gap), (x0, y0 - self.gap)
        elif self.side == "right":
            a, b = (x1 + self.gap, y1), (x1 + self.gap, y0)
        else:
            a, b = (x0 - self.gap, y0), (x0 - self.gap, y1)
        return np.array(a, float), np.array(b, float), np.array([nx, ny])

    def _shape(self):
        a, b, n = self._ends()
        v = b - a
        length = float(np.hypot(*v))
        if length <= 1e-9:
            return None, a, n
        depth = self.depth if self.depth is not None else float(np.clip(0.12 * length, 4.0, 9.0))
        Q = _brace_points(length, depth)
        u = v / length
        P = a + Q[:, :1] * u + Q[:, 1:] * n
        return P, a + u * length / 2 + n * depth, n

    def tip(self) -> tuple:
        """Where the brace points (x, y)."""
        _, tip, _ = self._shape()
        return (float(tip[0]), float(tip[1]))

    def _brace(self):
        """Draw the brace alone."""
        P, _, _ = self._shape()
        if P is None:
            return None
        color = self.color or _draw.INK
        if self.style == "line":
            return _draw.poly(P, stroke=color, width=self.width, fill=None, cap="round")
        return _draw.poly(_taper(P, self.width * 1.9), closed=True, fill=color, stroke=None)

    def _label(self):
        """Draw the label alone, beyond the tip."""
        if not (self.label_tex or self.text):
            return None
        _, tip, n = self._shape()
        if self.label_tex:
            box = _draw.texbox(self.label_tex, self.size)
        else:
            from .plaintext import textbox
            box = textbox(self.text, self.size, font=self.font)
        w, h = box["w"], box["h"]
        c = tip + n * (self.label_gap + abs(n[0]) * w / 2 + abs(n[1]) * h / 2)
        col = self.label_color or self.color or _draw.INK
        if self.label_tex:
            return _draw.tex(self.label_tex, float(c[0]), float(c[1]), self.size, col, anchor="center",
                             valign="middle")
        from .plaintext import text
        return text(self.text, float(c[0]), float(c[1]), self.size, col, anchor="center", valign="middle",
                    font=self.font)

    def with_label(self, label: str | None = None, text: str | None = None) -> "Brace":
        """The same brace with another label (LaTeX) or ``text``."""
        import copy
        b = copy.copy(self)
        b.label_tex, b.text = label, text
        b._bind()
        return b

    def __call__(self):
        self.brace()
        self.label()
        return self.tip()


class BraceBetweenPoints(Brace):
    """A curly brace from point ``a`` to point ``b`` (any direction), its tip pointing to ``direction`` (a vector;
    default: to the right of a → b on the page, so left to right points down), with a ``label`` / ``text`` as
    :class:`Brace`. ``a`` and ``b`` may be functions returning points (it follows them)."""

    def __init__(self, a, b, label: str | None = None, direction=None, **kw):
        super().__init__((0, 0, 1, 1), "bottom", label, **kw)
        self.a, self.b, self.direction = a, b, direction

    def _ends(self):
        a = np.asarray(self.a() if callable(self.a) else self.a, float)
        b = np.asarray(self.b() if callable(self.b) else self.b, float)
        v = b - a
        n = np.array([-v[1], v[0]]) / max(float(np.hypot(*v)), 1e-12)
        if self.direction is not None and float(np.dot(n, np.asarray(self.direction, float))) < 0:
            a, b, n = b, a, -n
        return a + n * self.gap, b + n * self.gap, n


def brace(target, side: str = "bottom", label: str | None = None, size: float = 9.0, color: str = _draw.INK,
          gap: float = 2.5, depth: float | None = None, width: float = 0.9, label_gap: float = 3.0,
          text: str | None = None, style: str = "taper") -> tuple:
    """A curly brace along one ``side`` of a target, drawn now (see :class:`Brace`); ``label`` (LaTeX) or ``text``
    beyond the tip. Returns the tip (x, y)."""
    return Brace(target, side, label, text, size, color, gap, depth, width, label_gap, style=style)()


def surround(target, pad: float = 3.0, color: str = "#1EAAF3", width: float = 1.2, radius: float = 3.0,
             fill: str | None = None, opacity: float | None = None):
    """A rounded box ``pad`` pt around a target (a highlight)."""
    x0, y0, x1, y1 = bbox(target)
    return _draw.rect(x0 - pad, y0 - pad, x1 - x0 + 2 * pad, y1 - y0 + 2 * pad, radius=radius, fill=fill,
                      stroke=color, width=width, opacity=opacity)


def underline(target, gap: float = 2.0, color: str = "#1EAAF3", width: float = 1.4, over: float = 1.0):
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
