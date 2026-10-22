"""Transport plans, drawn: coupling lines, McCann's displacement interpolation, the plan as a matrix, Sinkhorn's
annealing and Kantorovich potentials.

    plan = sp.ot_exact(mu, nu)
    lines = sp.CouplingLines(P, plan)        # a line per atom of the plan, ≤ 6 opacity classes by mass (≤ 6 paths)
    sx.add(lines); sx.play(lines.grow())     # the lines run from the sources to their targets
    mc = sp.McCann(P, plan)                  # the atoms of the plan at (1 − t) x + t y, colour mixed in OKLab
    sx.add(mc); sx.play(mc.to(1))            # t: 0 = the source measure, 1 = the target (each class keeps its own
                                             # time convention; here t runs from source to target)
    sx.add(sp.CouplingMatrix(plan, x, y, w, h))   # cells on the density ramp, run-merged: ≤ levels paths
    A = sp.SinkhornAnneal(mu, nu)            # entropic plans from ε = max C down, precomputed; A.to(1) anneals
    sx.add(sp.CouplingMatrix(A.P, …), A.lines(P), sp.KantorovichPotentials(P1, A))

Both read ``plan.X``, ``plan.Y`` (a plan from clouds) and the plan's support: an exact plan has at most n + m − 1
atoms, a permutation exactly n.
"""
from __future__ import annotations

import numpy as np

from ... import draw as _draw
from ...anim.timeline import Animation, Value
from ..theme import T

__all__ = ["CouplingLines", "McCann", "mass_classes", "CouplingMatrix", "SinkhornAnneal", "KantorovichPotentials"]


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


# ---------------------------------------------------------------- the plan as a matrix
def _runs_d(mask: np.ndarray, x0: float, y0: float, cw: float, ch: float) -> str:
    """Path data of the cells where ``mask`` is True, merged into one rectangle per run along each row
    (row 0 at the top)."""
    n, m = mask.shape
    pad = np.zeros((n, 1), bool)
    e = np.diff(np.hstack([pad, mask, pad]).astype(np.int8), axis=1)
    r0, c0 = np.nonzero(e == 1)
    r1, c1 = np.nonzero(e == -1)
    if not len(r0):
        return ""
    o0, o1 = np.lexsort((c0, r0)), np.lexsort((c1, r1))
    r, a, b = r0[o0], c0[o0], c1[o1]
    X = x0 + a * cw
    Y = y0 + r * ch
    Wd = (b - a) * cw
    vals = np.stack([X, Y, Wd, np.full(len(X), ch), -Wd], 1)
    return ("M%.2f,%.2fh%.2fv%.2fh%.2fZ" * len(X)) % tuple(vals.ravel().tolist())


class CouplingMatrix:
    """A transport plan as a matrix of cells in the box (x, y, w, h): row i (source atom, top to bottom) and column
    j (target atom), coloured on the density ramp by P_ij / max P (``gamma`` shapes the ramp), quantised into
    ``levels`` colours; cells of a level and above merge into runs along each row and are painted nested (lowest
    first), so a 64 × 64 plan is ``levels`` paths with no seams. ``plan``: an OTPlan, an array, or a function
    returning one (a live plan, e.g. ``anneal.P``). ``rows`` / ``cols``: orders to show the atoms in.
    ``marginals``: the source weights as bars on the left (sky) and the target weights on top (violet)."""

    def __init__(self, plan, x: float, y: float, w: float, h: float, levels: int = 10, gamma: float = 0.55,
                 rows=None, cols=None, marginals: bool = True, frame: bool = True, vmax=None):
        self.plan, self.x, self.y, self.w, self.h = plan, x, y, w, h
        self.levels, self.gamma, self.marginals, self.frame, self.vmax = levels, gamma, marginals, frame, vmax
        self.rows, self.cols = rows, cols
        self.__name__ = "CouplingMatrix"

    def matrix(self) -> np.ndarray:
        p = self.plan() if callable(self.plan) and not hasattr(self.plan, "P") else self.plan
        M = np.asarray(p.P if hasattr(p, "P") else p, float)
        if self.rows is not None:
            M = M[np.asarray(self.rows)]
        if self.cols is not None:
            M = M[:, np.asarray(self.cols)]
        return M

    def __call__(self):
        from ..theme import density_colors
        t = T()
        M = self.matrix()
        n, m = M.shape
        cw, ch = self.w / m, self.h / n
        top = float(M.max()) if self.vmax is None else float(self.vmax)
        s = _draw.session()
        if self.frame:
            _draw.rect(self.x, self.y, self.w, self.h, fill=t.panel, stroke=t.ghost, width=0.5)
        if top > 0:
            q = np.clip(M / top, 0, 1) ** self.gamma
            L = np.where(M > 0, np.maximum(np.ceil(q * self.levels - 1e-9), 1), 0).astype(int)  # 0: no mass
            cols = density_colors(0.18 + 0.82 * np.arange(1, self.levels + 1) / self.levels)
            for k in range(1, self.levels + 1):
                d = _runs_d(L >= k, self.x, self.y, cw, ch)
                if d:
                    s.queue("path.create", d=d, closed=True, appearance={"fill": cols[k - 1], "stroke": None})
        if self.marginals:
            a, b = M.sum(1), M.sum(0)
            gap, depth = 3.0, min(22.0, 0.14 * min(self.w, self.h))
            am, bm = max(a.max(), 1e-300), max(b.max(), 1e-300)
            ra = [[(self.x - gap - depth * v / am, self.y + i * ch + 0.12 * ch), (self.x - gap, self.y + i * ch + 0.12 * ch),
                   (self.x - gap, self.y + (i + 0.88) * ch), (self.x - gap - depth * v / am, self.y + (i + 0.88) * ch)]
                  for i, v in enumerate(a)]
            rb = [[(self.x + j * cw + 0.12 * cw, self.y - gap - depth * v / bm), (self.x + (j + 0.88) * cw, self.y - gap - depth * v / bm),
                   (self.x + (j + 0.88) * cw, self.y - gap), (self.x + j * cw + 0.12 * cw, self.y - gap)]
                  for j, v in enumerate(b)]
            _draw.multi(ra, closed=True, fill=t.sky, stroke=None)
            _draw.multi(rb, closed=True, fill=t.violet, stroke=None)
        _draw._check.add(_draw._check.Item("shape", (self.x, self.y, self.x + self.w, self.y + self.h), _draw._origin()))


# ---------------------------------------------------------------- Sinkhorn's annealing
class SinkhornAnneal:
    """Sinkhorn's ε-annealing, precomputed: entropic plans between ``mu`` and ``nu`` at ``stages`` values of ε
    spaced evenly in log ε from ``eps_hi`` (default max C) down to ``eps_lo`` (default 1e-3·max C), each warm
    started from the last, plus the exact plan (the limit ε → 0). ``s`` (a Value, 0 … 1) walks the schedule: frames
    only interpolate (log P between neighbouring stages). Read ``A.P()``, ``A.eps()``, ``A.cost()``, ``A.f()``,
    ``A.g()``; ``A.exact`` is the exact plan. ``A.to(1)`` anneals; draw with :class:`CouplingMatrix` (``A.P``),
    :meth:`lines` and :class:`KantorovichPotentials`."""

    def __init__(self, mu, nu, eps_hi=None, eps_lo=None, stages: int = 36, p: float = 2, C=None):
        from .ot import _setup, ot_exact, sinkhorn
        X, Y, a, b, Cm = _setup(mu, nu, C, p)
        self.X, self.Y, self.a, self.b, self.C = X, Y, a, b, Cm
        scale = float(np.abs(Cm).max()) or 1.0
        hi = scale if eps_hi is None else float(eps_hi)
        lo = 1e-3 * scale if eps_lo is None else float(eps_lo)
        self.epss = np.geomspace(hi, lo, int(stages))
        self.plans = []
        f = g = None
        for e in self.epss:
            pl = sinkhorn(mu, nu, e, C=C, p=p, tol=1e-9, init=None if f is None else (f, g))
            self.plans.append(pl)
            f, g = pl.u, pl.v
        self.exact = ot_exact(mu, nu, C=C, p=p) if C is None else ot_exact(a, b, C)
        self.s = Value(0.0)
        with np.errstate(divide="ignore"):
            self._logP = np.stack([np.log(pl.P) for pl in self.plans])
        self.costs = np.array([pl.cost for pl in self.plans])
        self.__name__ = "SinkhornAnneal"

    def to(self, s: float = 1.0, ease=None) -> Animation:
        return self.s.to(float(s), ease)

    def _at(self, s=None):
        s = float(np.clip(self.s() if s is None else s, 0, 1)) * (len(self.epss) - 1)
        k = min(int(np.floor(s)), len(self.epss) - 2)
        return k, s - k

    def P(self, s=None) -> np.ndarray:
        """The plan at schedule position s (default now): log-linear between stages, renormalised to mass 1."""
        k, u = self._at(s)
        with np.errstate(invalid="ignore"):
            L = (1 - u) * self._logP[k] + u * self._logP[k + 1]
        M = np.exp(np.nan_to_num(L, nan=-np.inf))
        return M / M.sum()

    def eps(self, s=None) -> float:
        k, u = self._at(s)
        return float(np.exp((1 - u) * np.log(self.epss[k]) + u * np.log(self.epss[k + 1])))

    def cost(self, s=None) -> float:
        return float((self.P(s) * self.C).sum())

    def f(self, s=None) -> np.ndarray:
        k, u = self._at(s)
        return (1 - u) * self.plans[k].u + u * self.plans[k + 1].u

    def g(self, s=None) -> np.ndarray:
        k, u = self._at(s)
        return (1 - u) * self.plans[k].v + u * self.plans[k + 1].v

    def plan(self, s=None):
        """The current plan as an OTPlan (points kept), for :class:`CouplingLines` and friends."""
        from .ot import OTPlan
        return OTPlan(self.P(s), self.C, self.a, self.b, self.f(s), self.g(s), self.X, self.Y, self.eps(s), "sinkhorn")

    def lines(self, P, color=None, width: float = 0.6, classes: int = 6, tol: float = 2e-3):
        """A drawing function: the current plan's coupling lines on the plot ``P`` (atoms above ``tol`` × the
        largest), in ``classes`` opacity classes — they thin out as ε falls."""
        def draw():
            CouplingLines(P, self.plan(), color=color, width=width, classes=classes, tol=tol)()
        draw.__name__ = "SinkhornLines"
        return draw


class KantorovichPotentials:
    """Kantorovich duality on a line, for 1D measures and the cost (x − y)²: the source potential f (sky dots and
    curve over the atoms x_i, on the plot ``P``) and, for a spread of target atoms y_j, the parabola
    x ↦ (x − y_j)² − g_j (violet, faint). Feasible potentials keep f under every parabola; an optimal pair touches it
    exactly on the support of the plan. The gaps C_ij − f_i − g_j on the plan's heaviest atoms are drawn as lilac
    bars: they close as Sinkhorn's ε → 0. ``source``: a :class:`SinkhornAnneal` (live) or a fixed OTPlan from 1D
    points. Potentials are only defined up to (f + c, g − c): ``center=True`` shifts f to mean 0 (weighted)."""

    def __init__(self, P, source, parabolas: int = 12, gaps: int = 24, center: bool = True):
        self.P, self.src = P, source
        self.parabolas, self.gaps, self.center = parabolas, gaps, center
        self.__name__ = "KantorovichPotentials"

    def _state(self):
        s = self.src
        if isinstance(s, SinkhornAnneal):
            x, y, f, g, Pm, C, a = s.X[:, 0], s.Y[:, 0], s.f(), s.g(), s.P(), s.C, s.a
        else:
            x, y, f, g, Pm, C, a = s.X[:, 0], s.Y[:, 0], s.u, s.v, s.P, s.C, s.a
        if self.center:
            c = float(a @ f)
            f, g = f - c, g + c
        return x, y, f, g, Pm, C

    def gaps_now(self) -> np.ndarray:
        """|C_ij − f_i − g_j| on the heaviest atoms of the current plan."""
        x, y, f, g, Pm, C = self._state()
        k = np.argsort(-Pm.ravel())[:self.gaps]
        i, j = np.unravel_index(k, Pm.shape)
        return np.abs(C[i, j] - f[i] - g[j])

    def __call__(self):
        from ..sampling import clip_polyline, clip_segments
        t = T()
        P = self.P
        x, y, f, g, Pm, C = self._state()
        xs = np.linspace(P.xa, P.xb, 160)
        box = (P.x0, P.y0, P.x0 + P.w, P.y0 + P.h)
        big = 10 * (P.yb - P.ya)
        js = np.argsort(y)[np.linspace(0, len(y) - 1, min(self.parabolas, len(y))).round().astype(int)]
        runs = []
        for j in js:
            par = (xs - y[j]) ** 2 - g[j]
            runs += clip_polyline(np.c_[P.X(xs), P.Y(np.clip(par, P.ya - big, P.yb + big))], box)
        _draw.multi(runs, stroke=t.violet, width=0.6, fill=None, opacity=45)
        o = np.argsort(x)
        pts = np.c_[P.X(x[o]), P.Y(np.clip(f[o], P.ya - big, P.yb + big))]
        _draw.multi(clip_polyline(pts, box), stroke=t.sky, width=1.1, fill=None, opacity=70)
        k = np.argsort(-Pm.ravel())[:self.gaps]
        i, j = np.unravel_index(k, Pm.shape)
        top = np.clip(C[i, j] - g[j], P.ya - big, P.yb + big)
        A = np.c_[P.X(x[i]), P.Y(np.clip(f[i], P.ya - big, P.yb + big))]
        B = np.c_[P.X(x[i]), P.Y(top)]
        keep, t0, t1 = clip_segments(A, B, box)
        if keep.any():
            d = B[keep] - A[keep]
            a0 = A[keep] + t0[keep, None] * d
            a1 = A[keep] + t1[keep, None] * d
            _draw.multi([[p0, p1] for p0, p1 in zip(a0, a1)], stroke=t.lilac, width=1.6, fill=None, cap="round")
        ok = (pts[:, 1] >= box[1]) & (pts[:, 1] <= box[3])
        if ok.any():
            _draw.dots(pts[ok], 1.8, t.sky)
