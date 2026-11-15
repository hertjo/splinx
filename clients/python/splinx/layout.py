"""Placing drawings relative to each other in groups, rows, columns and grids, beside, aligned or at an edge.

This module arranges drawings without computing coordinates by hand. Each helper wraps drawing functions so that
their position is found when they are drawn, from the boxes of what they are placed against; the results are
drawing functions again, so they work with the animation block (:mod:`splinx.anim`) and with the annotations of
:mod:`splinx.annotate`. The helpers are available as ``sx.arrange``, ``sx.next_to`` and so on.

    title = lambda: sx.tex(r"$f(x) = x^2$", 0, 0, 20)
    box = lambda: sx.rect(0, 0, 60, 40)
    a, b, c = sx.arrange(box, box, title, direction="right", buff=12, at=(150, 80))   # a row, centred there
    label = sx.next_to(lambda: sx.tex("area", 0, 0, 9), a, "below", buff=4)          # under the first box
    sx.add(a, b, c, label)

Every helper takes drawing functions (or :class:`~splinx.morph.Drawing` s) and returns new drawing functions that
draw the original moved into place, so they can be shown, animated and placed again like any other. Positions are
worked out when they are drawn, from the boxes of what they are placed against, so a drawing placed next to one
that moves (it reads a :class:`~splinx.transitions.Value`) follows it. The moved drawing is drawn as outlines (in
the app, a LaTeX label placed this way is not a live equation).
"""
from __future__ import annotations

import numpy as np

from .annotate import bbox
from .anim.morphs import Drawing, capture

__all__ = ["group", "shift", "scale", "rotate", "move_to", "next_to", "align_to", "to_edge", "arrange", "grid"]

_DIRS = {"right": (1, 0), "left": (-1, 0), "up": (0, -1), "above": (0, -1), "top": (0, -1), "down": (0, 1),
         "below": (0, 1), "bottom": (0, 1)}


class Placed:
    """A drawing moved into place by an affine map worked out each time it is drawn.

    ``obj`` is drawn through the 2 by 3 affine matrix that ``where()`` returns at that moment."""

    def __init__(self, obj, where, name=None):
        self.obj, self.where = obj, where
        self.__name__ = name or getattr(obj, "__name__", "placed")

    def __call__(self):
        M = self.where()
        if M is None:
            draw(self.obj)
            return
        capture(self.obj).transformed(M)()


def draw(obj):
    obj() if callable(obj) else None


def _box(obj):
    return np.array(bbox(obj), float)


def _point(box, anchor: str):
    x0, y0, x1, y1 = box
    w = anchor.lower().split()
    return np.array([x0 if "left" in w else x1 if "right" in w else (x0 + x1) / 2,
                     y0 if "top" in w else y1 if "bottom" in w else (y0 + y1) / 2])


def _shift(d):
    return [[1, 0, float(d[0])], [0, 1, float(d[1])]]


def group(*objs):
    """Combine drawings into one drawing function that draws all of ``objs`` in order.

    The group can be animated or placed as one."""
    def g():
        for o in objs:
            draw(o)
    g.parts = objs
    return g


def shift(obj, dx: float = 0.0, dy: float = 0.0):
    """Return ``obj`` moved by ``(dx, dy)`` pt."""
    return Placed(obj, lambda: _shift((dx, dy)))


def scale(obj, k: float, about: str | tuple = "center"):
    """Return ``obj`` scaled ``k`` times about its centre, a point of its box (``"top left"``…) or a given point."""
    def where():
        p = _point(_box(obj), about) if isinstance(about, str) else np.asarray(about, float)
        return [[k, 0, p[0] * (1 - k)], [0, k, p[1] * (1 - k)]]
    return Placed(obj, where)


def rotate(obj, angle: float, about: str | tuple = "center"):
    """Return ``obj`` turned ``angle`` degrees clockwise on the page about its centre, a point of its box or a point."""
    from .anim.timeline import _about

    def where():
        p = _point(_box(obj), about) if isinstance(about, str) else np.asarray(about, float)
        return _about(p, 1.0, angle)
    return Placed(obj, where)


def move_to(obj, point, anchor: str = "center"):
    """Return ``obj`` moved so that its centre, or another point of its box, lies at ``point``.

    ``anchor`` names the point of the box (``"left"``, ``"top right"``…); ``point`` may be another drawing (its
    centre)."""
    def where():
        to = _point(_box(point), "center") if callable(point) or isinstance(point, Drawing) else np.asarray(point, float)
        return _shift(to - _point(_box(obj), anchor))
    return Placed(obj, where)


def next_to(obj, target, direction: str = "right", buff: float = 6.0, align: str = "center"):
    """Return ``obj`` placed beside ``target``, a given distance apart.

    ``target`` is a drawing, a Drawing or a box ``(x0, y0, x1, y1)``; ``direction`` is ``"right"``,
    ``"left"``, ``"above"`` or ``"below"``, ``buff`` pt apart; ``align`` lines up their ``"center"``s or, across
    the direction, their ``"top"``/``"bottom"`` (left/right) or ``"left"``/``"right"`` (above/below) edges."""
    dx, dy = _DIRS[direction]

    def where():
        a, t = _box(obj), _box(target)
        if dx:
            x = t[2] + buff - a[0] if dx > 0 else t[0] - buff - a[2]
            y = {"top": t[1] - a[1], "bottom": t[3] - a[3]}.get(align, (t[1] + t[3]) / 2 - (a[1] + a[3]) / 2)
        else:
            y = t[3] + buff - a[1] if dy > 0 else t[1] - buff - a[3]
            x = {"left": t[0] - a[0], "right": t[2] - a[2]}.get(align, (t[0] + t[2]) / 2 - (a[0] + a[2]) / 2)
        return _shift((x, y))
    return Placed(obj, where)


def align_to(obj, target, edge: str = "left"):
    """Return ``obj`` moved across so that one of its edges lines up with the same edge of ``target``.

    ``edge`` is ``"left"``, ``"right"``, ``"top"``, ``"bottom"``, ``"center x"`` or ``"center y"``."""
    def where():
        a, t = _box(obj), _box(target)
        d = {"left": (t[0] - a[0], 0), "right": (t[2] - a[2], 0), "top": (0, t[1] - a[1]), "bottom": (0, t[3] - a[3]),
             "center x": ((t[0] + t[2] - a[0] - a[2]) / 2, 0), "center y": (0, (t[1] + t[3] - a[1] - a[3]) / 2)}[edge]
        return _shift(d)
    return Placed(obj, where)


def to_edge(obj, edge: str = "top", buff: float = 10.0, canvas=None):
    """Return ``obj`` moved to an edge or corner of the canvas, ``buff`` pt in.

    ``edge`` is ``"top"``, ``"left"``, ``"bottom right"`` and so on; ``canvas=(W, H)`` defaults to the figure being
    drawn."""
    from . import check

    def where():
        W, H = canvas or check._canvas
        a = _box(obj)
        w = edge.lower().split()
        x = buff - a[0] if "left" in w else W - buff - a[2] if "right" in w else 0.0
        y = buff - a[1] if "top" in w else H - buff - a[3] if "bottom" in w else 0.0
        return _shift((x, y))
    return Placed(obj, where)


def arrange(*objs, direction: str = "right", buff: float = 8.0, align: str = "center", at=None):
    """Place drawings in a row or a column and return the placed drawing functions, in order.

    ``direction="right"`` or ``"left"`` makes a row, ``"below"`` or ``"above"`` a column; neighbours are ``buff``
    pt apart and lined up by ``align`` (see :func:`next_to`). The first stays where it is unless ``at=(x, y)`` puts
    the centre of the whole there."""
    if not objs:
        return ()
    out = [objs[0]]
    for o in objs[1:]:
        out.append(next_to(o, out[-1], direction, buff, align))
    if at is None:
        return tuple(out)
    whole = group(*out)
    return tuple(_centred(o, whole, at) for o in out)


def _centred(obj, whole, at):
    """``obj`` moved by what centres ``whole`` on ``at``."""
    def where():
        return _shift(np.asarray(at, float) - _point(_box(whole), "center"))
    return Placed(obj, where)


def grid(objs, cols: int, buff: float = 8.0, at=None, cell=None):
    """Place drawings in a grid of ``cols`` columns, each centred in its cell.

    Cells are as big as the biggest drawing (or ``cell=(w, h)``), with ``buff`` pt between them; the grid's top-left
    corner is at the first drawing's, or its centre at ``at``."""
    objs = list(objs)
    if not objs or cols < 1:
        return ()

    def size():
        if cell is not None:
            return np.asarray(cell, float)
        boxes = np.array([_box(o) for o in objs])
        return np.array([(boxes[:, 2] - boxes[:, 0]).max(), (boxes[:, 3] - boxes[:, 1]).max()])

    def origin():
        cw, ch = size()
        rows = -(-len(objs) // cols)
        if at is None:
            return _box(objs[0])[:2]
        return np.asarray(at, float) - [(cols * cw + (cols - 1) * buff) / 2, (rows * ch + (rows - 1) * buff) / 2]

    def placed(i, o):
        def where():
            cw, ch = size()
            r, c = divmod(i, cols)
            centre = origin() + [c * (cw + buff) + cw / 2, r * (ch + buff) + ch / 2]
            return _shift(centre - _point(_box(o), "center"))
        return Placed(o, where)
    return tuple(placed(i, o) for i, o in enumerate(objs))
