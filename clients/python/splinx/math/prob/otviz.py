"""Transport plans, drawn: coupling lines and McCann's displacement interpolation.

    plan = sp.ot_exact(mu, nu)
    lines = sp.CouplingLines(P, plan)        # a line per atom of the plan, ≤ 6 opacity classes by mass (≤ 6 paths)
    sx.add(lines); sx.play(lines.grow())     # the lines run from the sources to their targets
    mc = sp.McCann(P, plan)                  # the atoms of the plan at (1 − t) x + t y, colour mixed in OKLab
    sx.add(mc); sx.play(mc.to(1))            # t: 0 = the source measure, 1 = the target (each class keeps its own
                                             # time convention; here t runs from source to target)

Both read ``plan.X``, ``plan.Y`` (a plan from clouds) and the plan's support: an exact plan has at most n + m − 1
atoms, a permutation exactly n.
"""
from __future__ import annotations

import numpy as np

from ... import draw as _draw
from ...anim.timeline import Animation, Value
from ..theme import T

__all__ = ["CouplingLines", "McCann", "mass_classes"]


def mass_classes(m, k: int = 6) -> np.ndarray:
    """Class 0 … k−1 of each mass, binned evenly in log mass between the smallest and the largest (all equal: 0)."""
    m = np.asarray(m, float)
    if not len(m):
        return np.zeros(0, int)
    lo, hi = np.log(m.min()), np.log(m.max())
    if hi - lo < 1e-9:
        return np.full(len(m), k - 1 if k > 1 else 0)
    return np.minimum(((np.log(m) - lo) / (hi - lo) * k).astype(int), k - 1)


def _pt(P, Z):
    return Z if P is None else np.c_[P.X(Z[:, 0]), P.Y(Z[:, 1])]


class CouplingLines:
    """The lines x_i → y_j of a plan's atoms on the plot ``P`` (``P=None``: points already in pt), drawn in up to
    ``classes`` opacity classes by mass (log-binned; one path each, lightest first). ``progress`` (a Value, 0 … 1)
    is how far each line runs from its source; ``shown`` scales the opacity. ``color``: default soft.
    ``max_lines``: only the heaviest atoms."""

    def __init__(self, P, plan, color=None, width: float = 0.6, classes: int = 6, opacity=(22, 85),
                 progress: float = 1.0, max_lines: int | None = None, tol: float = 1e-9):
        if plan.X is None or plan.Y is None:
            raise ValueError("CouplingLines: a plan between point clouds (ot_exact / sinkhorn of Clouds or points)")
        self.P, self.plan = P, plan
        i, j, m = plan.support(tol)
        if max_lines is not None:
            i, j, m = i[:max_lines], j[:max_lines], m[:max_lines]
        self.i, self.j, self.m = i, j, m
        self.cls = mass_classes(m, classes)
        self._spread = len(m) > 0 and m.max() > m.min() * (1 + 1e-9)
        self.classes, self.width, self.color, self.op = classes, width, color, opacity
        self.progress, self.shown = Value(float(progress)), Value(1.0)
        self._A = _pt(P, np.asarray(plan.X, float)[i, :2])
        self._B = _pt(P, np.asarray(plan.Y, float)[j, :2])
        self.__name__ = "CouplingLines"

    def grow(self, to: float = 1.0, ease=None) -> Animation:
        """The lines run out from the sources to ``to`` of their length."""
        return self.progress.to(float(to), ease)

    def fade(self, to: float = 0.0, ease=None) -> Animation:
        return self.shown.to(float(to), ease)

    def __call__(self):
        u, s = float(self.progress()), float(self.shown())
        if u <= 1e-4 or s <= 1e-4 or not len(self._A):
            return
        from ...plot.fields import _emit
        A = self._A
        B = A + (self._B - A) * u
        col = self.color or T().soft
        lo, hi = self.op
        for c in range(self.classes):
            sel = self.cls == c
            if not sel.any():
                continue
            op = lo + (hi - lo) * (c / max(self.classes - 1, 1)) if self._spread else 0.55 * hi
            _emit(np.stack([A[sel], B[sel]], 1), False, {"stroke": col, "width": self.width, "fill": None,
                                                         "opacity": op * s, "cap": "round"})


class McCann:
    """McCann's displacement interpolation of a plan on the plot ``P``: each atom (i, j, m) of the plan at
    (1 − t) x_i + t y_j, coloured from ``colors[0]`` (the source, default sky) to ``colors[1]`` (the target,
    default violet) mixed in OKLab. Time convention: t = 0 is the source measure, t = 1 the target; ``t`` is a
    Value (``mc.to(1)`` animates it). Atoms are drawn as particles of radius ``r`` (scaled by √(mass / mean mass)
    in up to 4 size classes when the masses differ, ``sized=True``). ``paths``: also the straight segments, faint."""

    def __init__(self, P, plan, t: float = 0.0, colors=None, r: float = 1.6, sized: bool = True, paths=False,
                 opacity: float = 100, tol: float = 1e-9):
        if plan.X is None or plan.Y is None:
            raise ValueError("McCann: a plan between point clouds")
        self.P, self.plan = P, plan
        i, j, m = plan.support(tol)
        self.i, self.j, self.m = i, j, m
        self.x = np.asarray(plan.X, float)[i, :2]
        self.y = np.asarray(plan.Y, float)[j, :2]
        self.t = Value(float(t))
        self.colors, self.r, self.paths, self.opacity = colors, r, paths, opacity
        rel = np.sqrt(m / m.mean()) if len(m) else m
        self.size_cls = np.zeros(len(m), int) if not sized or np.ptp(rel) < 0.05 else np.minimum(
            ((rel - rel.min()) / max(np.ptp(rel), 1e-12) * 4).astype(int), 3)
        self._sizes = [rel[self.size_cls == c].mean() if (self.size_cls == c).any() else 1.0 for c in range(4)]
        self.__name__ = "McCann"

    def to(self, t: float = 1.0, ease=None) -> Animation:
        return self.t.to(float(t), ease)

    def positions(self, t: float | None = None) -> np.ndarray:
        """The atoms at time t (data units), (k, 2)."""
        t = float(self.t()) if t is None else float(t)
        return (1 - t) * self.x + t * self.y

    def color(self, t: float | None = None) -> str:
        from ...anim.morphs import lerp_color
        t = float(self.t()) if t is None else float(t)
        c0, c1 = self.colors or (T().sky, T().violet)
        return lerp_color(c0, c1, float(np.clip(t, 0, 1)))

    def __call__(self):
        from .bands import particles
        t = float(self.t())
        col = self.color(t)
        if self.paths:
            from ...plot.fields import _emit
            seg = np.stack([_pt(self.P, self.x), _pt(self.P, self.y)], 1)
            _emit(seg, False, {"stroke": T().soft if self.paths is True else self.paths, "width": 0.4,
                               "fill": None, "opacity": 30, "cap": "round"})
        Z = self.positions(t)
        for c in range(4):
            sel = self.size_cls == c
            if sel.any():
                particles(self.P, Z[sel], r=self.r * (self._sizes[c] if np.ptp(self._sizes) > 0 else 1.0),
                          color=col, opacity=self.opacity)
