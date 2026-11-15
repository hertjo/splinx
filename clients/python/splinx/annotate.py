"""Annotations for explainers, such as braces with labels, boxes around things and highlighted parts of LaTeX labels.

These helpers point at something already on the page and say what it is: a brace under a term, a box round a
result, a line linking a symbol to the part of the picture it stands for. They measure their targets when drawn,
so they follow drawings that move, and they combine with the placement helpers of :mod:`splinx.layout` and the
animations of :mod:`splinx.anim`.

    eq = lambda: sx.tex(r"$a^2 + b^2 = c^2$", 150, 80, 28, anchor="center", colors={"c^2": "#0500b5"})
    sx.brace(sx.part(eq, "c^2"), "bottom", r"hypotenuse$^2$")     # a brace under one term, with a label
    sx.surround(eq, pad=4)                                         # a box around the whole
    sx.link(eq, "c^2", square, amount=k(), color="#1EAAF3")       # the term and what it is, lit together

A *target* is a box ``(x0, y0, x1, y1)`` in pt, a :class:`~splinx.morph.Drawing` or a drawing function (measured
by capturing it, nothing drawn).
"""
from __future__ import annotations

import numpy as np

from . import draw as _draw
from .anim.morphs import Drawing, capture

__all__ = ["brace", "Brace", "BraceBetweenPoints", "surround", "part", "bbox", "underline", "cross", "backdrop", "link"]


def bbox(target) -> tuple:
    """Return the box ``(x0, y0, x1, y1)`` of a target (see the module docs)."""
    if isinstance(target, (tuple, list, np.ndarray)) and len(target) == 4 and np.isscalar(target[0]):
        return tuple(float(v) for v in target)
    return capture(target).bbox()


def part(obj, name) -> Drawing:
    """Return the glyphs of a LaTeX label that carry the part ``name``.

    The part is a ``\\morphid{name}{…}`` tag or a part given in ``sx.tex(..., colors={name: …})``. The result is an
    empty Drawing when there are none."""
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
    """A curly brace along one side of a target, with an optional label, as a drawing function.

    ``side`` is ``"bottom"``, ``"top"``, ``"left"`` or ``"right"``; the brace sits ``gap`` pt from the target,
    ``depth`` pt deep (default from its length), its tip pointing away. It is measured when drawn, so it follows a
    target that moves. ``label``: LaTeX beyond the tip, or ``text``: plain text (``font=``);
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
        """Return the point ``(x, y)`` the brace points to."""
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
        """Return the same brace with another label (LaTeX) or ``text``."""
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
    """A curly brace from point ``a`` to point ``b``, in any direction, labelled as a :class:`Brace`.

    Its tip points along ``direction``, a vector; by default it points to the right of the way from ``a`` to ``b``
    on the page, so a brace drawn left to right points down. ``label`` and ``text`` are as for :class:`Brace`.
    ``a`` and ``b`` may be functions returning points, and the brace follows them."""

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
    """Draw a curly brace along one side of a target now and return its tip ``(x, y)``.

    ``label`` (LaTeX) or ``text`` goes beyond the tip; see :class:`Brace`."""
    return Brace(target, side, label, text, size, color, gap, depth, width, label_gap, style=style)()


def surround(target, pad: float = 3.0, color: str = "#1EAAF3", width: float = 1.2, radius: float = 3.0,
             fill: str | None = None, opacity: float | None = None):
    """Draw a rounded box ``pad`` pt around a target, as a highlight."""
    x0, y0, x1, y1 = bbox(target)
    return _draw.rect(x0 - pad, y0 - pad, x1 - x0 + 2 * pad, y1 - y0 + 2 * pad, radius=radius, fill=fill,
                      stroke=color, width=width, opacity=opacity)


def underline(target, gap: float = 2.0, color: str = "#1EAAF3", width: float = 1.4, over: float = 1.0):
    """Draw a line ``gap`` pt under a target, reaching ``over`` pt past its ends."""
    x0, y0, x1, y1 = bbox(target)
    return _draw.poly([(x0 - over, y1 + gap), (x1 + over, y1 + gap)], stroke=color, width=width, cap="round")


def cross(target, color: str = "#D64545", width: float = 1.8, pad: float = 2.0):
    """Draw a cross over a target, striking it out."""
    x0, y0, x1, y1 = bbox(target)
    x0, y0, x1, y1 = x0 - pad, y0 - pad, x1 + pad, y1 + pad
    return _draw.multi([[(x0, y0), (x1, y1)], [(x0, y1), (x1, y0)]], stroke=color, width=width, cap="round")


def backdrop(target, pad: float = 3.0, color: str = "#FFFFFF", opacity: float = 85.0, radius: float = 2.0):
    """Draw a filled box behind a target, so it reads over busy art; draw it before the target."""
    x0, y0, x1, y1 = bbox(target)
    return _draw.rect(x0 - pad, y0 - pad, x1 - x0 + 2 * pad, y1 - y0 + 2 * pad, radius=radius, fill=color,
                      stroke=None, opacity=opacity)


def _target_box(target):
    """``target`` as a box: a box, a drawing (function or Drawing) measured, or a (Scene3D, points) pair (the
    visible points' extent)."""
    if isinstance(target, tuple) and len(target) == 2 and hasattr(target[0], "proj"):
        S, P = target
        P = np.atleast_2d(np.asarray(P, float))
        keep = S.visible(P[:, 0], P[:, 1], P[:, 2], eps=0.02)
        if not keep.any():
            return None, None
        x, y, _ = S.proj(P[keep, 0], P[keep, 1], P[keep, 2])
        return (float(x.min()), float(y.min()), float(x.max()), float(y.max())), np.c_[x, y]
    if isinstance(target, (tuple, list)) and len(target) == 4 and all(np.isscalar(v) for v in target):
        return tuple(map(float, target)), None
    d = capture(target)
    if not d.items:
        return None, None
    pts = np.concatenate([it.points() for it in d.items])
    return (float(pts[:, 0].min()), float(pts[:, 1].min()), float(pts[:, 0].max()), float(pts[:, 1].max())), None


def link(eq, part_name: str, target, amount: float = 1.0, color: str = "#1EAAF3", connector: bool = True,
         bend: float = 30.0, glow: bool = True, dots: float = 2.2):
    """Light up a term of an equation together with the thing it stands for, joined by a curved connector.

    The term ``part_name`` of the equation ``eq`` (a ``colors={part: …}`` part or ``\\morphid`` tag of an ``sx.tex``
    label) and ``target`` are both shown in ``color``, so the reader sees which symbol is which part of the
    picture. ``target``: a drawing (function or
    Drawing; recoloured and glowing), a box (x0, y0, x1, y1; outlined) or ``(S, points)`` (points of a Scene3D,
    the visible ones glowing). ``amount`` 0…1 brings it in (an ``sx.Value`` read each frame animates it); draw
    after ``eq`` and the picture."""
    from .anim.morphs import path_d
    k = float(np.clip(amount() if callable(amount) else amount, 0.0, 1.0))
    if k <= 0.005:
        return None
    term = part(eq, part_name)
    if not term.items:
        raise ValueError(f"link: the equation has no part {part_name!r} (tag it with colors={{{part_name!r}: …}})")
    op = 100 * k
    ap = _draw._look(fill=color, stroke=None, opacity=op, glow={"color": color, "size": 8} if glow else None)
    s = _draw.session()
    s.queue("path.create", d=path_d([sc for it in term.items for sc in it.subs]), closed=True, appearance=ap)
    tb = term.bbox()
    box, pts = _target_box(target)
    if box is None:
        return None
    if pts is not None:   # points of a 3D scene: the visible ones, in the colour
        _draw.dots(pts, dots, color, opacity=op)
    elif isinstance(target, (tuple, list)) and len(target) == 4:
        _draw.rect(box[0] - 3, box[1] - 3, box[2] - box[0] + 6, box[3] - box[1] + 6, radius=6, fill=None,
                   stroke=color, width=1.4, opacity=op, glow=glow or None)
    else:
        d = capture(target)
        ap_t = _draw._look(fill=None, stroke=color, width=1.6, opacity=op, glow={"color": color, "size": 8} if glow else None)
        s.queue("path.create", d=path_d([sc for it in d.items for sc in it.subs]), closed=False, appearance=ap_t)
    if connector:
        b = np.array([(box[0] + box[2]) / 2, (box[1] + box[3]) / 2])
        eb = _target_box(eq)[0] or tb   # the whole equation: the connector leaves it without crossing its symbols
        tx, ty = (tb[0] + tb[2]) / 2, (tb[1] + tb[3]) / 2
        pad, gap = 5.0, 7.0
        if b[1] < eb[1]:                       # target above the equation: leave upwards, above the term
            a, out = np.array([tx, eb[1] - pad]), np.array([0.0, -1.0])
        elif b[1] > eb[3]:                     # below: leave downwards
            a, out = np.array([tx, eb[3] + pad]), np.array([0.0, 1.0])
        elif b[0] > eb[2]:                     # beside: leave from the equation's side, level with the term
            a, out = np.array([eb[2] + pad, ty]), np.array([1.0, 0.0])
        else:
            a, out = np.array([eb[0] - pad, ty]), np.array([-1.0, 0.0])
        # stop a clear gap outside the target, arriving square to it from the side the connector set off towards:
        # leaving upwards, it bridges over and comes down onto the target's top (a segment's middle, a box's top);
        # leaving downwards, it comes straight down onto the target's top (bridging under it would cross the
        # target, a label below the equation); leaving sideways, it comes in level to the target's near side
        lo, hi = np.array(box[:2]) - gap, np.array(box[2:]) + gap
        if out[1] < 0:
            end = np.array([b[0], lo[1]])
            into = -out
        elif out[1] > 0:
            end = np.array([b[0], lo[1]])
            into = out
        else:
            end = np.array([lo[0] if out[0] > 0 else hi[0], b[1]])
            into = out
        # a cubic that sets off the way it leaves the equation and comes in square to the target (the bend sets how
        # far the handles reach); drawn up to `amount`, its arrowhead at the end
        L = float(np.linalg.norm(end - a)) * (0.25 + min(abs(bend), 90.0) / 180.0)
        P = np.array([a, a + out * L, end - into * L, end])
        tt = np.linspace(0.0, k, max(int(48 * k), 2))[:, None]
        curve = ((1 - tt) ** 3) * P[0] + 3 * ((1 - tt) ** 2) * tt * P[1] + 3 * (1 - tt) * tt ** 2 * P[2] + tt ** 3 * P[3]
        tip = curve[-1]
        heading = 3 * (1 - k) ** 2 * (P[1] - P[0]) + 6 * (1 - k) * k * (P[2] - P[1]) + 3 * k ** 2 * (P[3] - P[2])
        heading = heading / (float(np.linalg.norm(heading)) or 1.0)
        _draw.poly(curve[:-1], stroke=color, width=1.2, fill=None, glow={"color": color, "size": 4} if glow else None)
        _draw.arrow(tip - heading * 6.0, tip, color, 1.2, head=5)
    return box
