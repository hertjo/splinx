"""Drawing transport plans as coupling lines, displacement interpolations, plan matrices, annealing and potentials.

This module turns the plans of :mod:`ot` into figures and animations. It draws a plan's coupling lines, McCann's
displacement interpolation, the plan as a matrix of cells, Sinkhorn's annealing from blurred to sharp plans,
Kantorovich potentials on a line, one-dimensional quantile functions and the Brenier map between two Gaussians. Each
class is a drawing function with animatable values, so it can be added to a scene and played.

    plan = sp.ot_exact(mu, nu)
    lines = sp.CouplingLines(P, plan)        # a line per atom of the plan, at most 6 opacity classes (6 paths)
    sx.add(lines); sx.play(lines.grow())     # the lines run from the sources to their targets
    mc = sp.McCann(P, plan)                  # the plan's atoms moving from source to target
    sx.add(mc); sx.play(mc.to(1))            # t: 0 is the source measure, 1 the target
    sx.add(sp.CouplingMatrix(plan, x, y, w, h))   # cells on the density ramp, run-merged: at most `levels` paths
    A = sp.SinkhornAnneal(mu, nu)            # entropic plans from a large eps down, precomputed; A.to(1) anneals
    sx.add(sp.CouplingMatrix(A.P, x, y, w, h), A.lines(P), sp.KantorovichPotentials(P1, A))
    q = sp.QuantileView(P, x, y)             # both quantile functions, the area between them; q.to(1) mixes them
    gb = sp.GaussianBrenier(P, m1, S1, m2, S2)   # ellipses, samples on the Brenier map, the geodesic; gb.to(1)

The plan views read ``plan.X`` and ``plan.Y`` (so the plan must come from clouds) and the plan's support: an exact
plan has at most $n + m - 1$ atoms, a permutation exactly $n$."""
from __future__ import annotations

import numpy as np

from ... import draw as _draw
from ...anim.timeline import Animation, Value
from ..theme import T

__all__ = ["CouplingLines", "McCann", "mass_classes", "CouplingMatrix", "SinkhornAnneal", "KantorovichPotentials",
           "QuantileView", "GaussianBrenier", "ellipse_points"]


def mass_classes(m, k: int = 6) -> np.ndarray:
    r"""Bin masses into classes $0, \dots, k - 1$, evenly in $\log m$ between the smallest and the largest mass.

    When all masses are equal every mass gets the top class."""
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
    r"""The lines $x_i \to y_j$ of a plan's atoms on a plot, in a few opacity classes by mass.

    The lines are drawn on the plot ``P`` (``P=None``: the points are already in pt), in up to ``classes`` opacity
    classes binned in log mass, one path per class, lightest first.

    - ``progress`` (a Value from 0 to 1) is how far each line runs from its source.
    - ``shown`` scales the opacity; ``color`` defaults to the theme's soft colour.
    - ``max_lines`` keeps only the heaviest atoms."""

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
        """Animate the lines running out from the sources to the fraction ``to`` of their length."""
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
    r"""McCann's displacement interpolation of a plan, as particles moving from the source to the target.

    Each atom $(i, j, m)$ of the plan sits at $(1 - t)\, x_i + t\, y_j$ on the plot ``P``, coloured from
    ``colors[0]`` (the source, default sky) to ``colors[1]`` (the target, default violet), mixed in OKLab.

    Time convention: $t = 0$ is the source measure and $t = 1$ the target; ``t`` is a Value and ``mc.to(1)``
    animates it. Atoms are drawn as particles of radius ``r``; when the masses differ and ``sized=True`` the radius
    is scaled by $\sqrt{m / \bar m}$ ($\bar m$ the mean mass) in up to 4 size classes. ``paths`` also draws the
    straight segments, faintly."""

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
        """The atoms at time ``t`` (default the current value), in data units, shape (k, 2)."""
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
    """Path data of the cells where ``mask`` is True, merged into one rectangle per run along each row (row 0 at
    the top)."""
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
    r"""A transport plan drawn as a matrix of coloured cells in the box (x, y, w, h).

    Row $i$ is a source atom (top to bottom) and column $j$ a target atom. Cells are coloured on the density ramp by
    $P_{ij} / \max P$ (``gamma`` shapes the ramp) and quantised into ``levels`` colours. Cells at a level or above
    merge into runs along each row and are painted nested, lowest first, so a $64 \times 64$ plan becomes ``levels``
    paths with no seams.

    - ``plan``: an OTPlan, an array, or a function returning one (a live plan, such as ``anneal.P``).
    - ``rows`` / ``cols``: orders in which to show the atoms.
    - ``marginals``: the source weights as bars on the left (sky) and the target weights on top (violet)."""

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
    r"""Sinkhorn's $\varepsilon$-annealing, precomputed, so that frames only interpolate between stored plans.

    Entropic plans between ``mu`` and ``nu`` are computed at ``stages`` values of $\varepsilon$, evenly spaced in
    $\log \varepsilon$ from ``eps_hi`` (default $\max C$) down to ``eps_lo`` (default $10^{-3} \max C$), each
    warm-started from the last, together with the exact plan (the limit $\varepsilon \to 0$).

    ``s`` (a Value from 0 to 1) walks the schedule; between neighbouring stages $\log P$ is interpolated linearly.
    Read ``A.P()``, ``A.eps()``, ``A.cost()``, ``A.f()``, ``A.g()``; ``A.exact`` is the exact plan and ``A.to(1)``
    anneals. Draw it with :class:`CouplingMatrix` (pass ``A.P``), :meth:`lines` and :class:`KantorovichPotentials`."""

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
        """The plan at schedule position ``s`` (default now), log-linear between stages and renormalised to mass 1."""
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
        """The current plan as an OTPlan with its points, for :class:`CouplingLines` and the other plan views."""
        from .ot import OTPlan
        return OTPlan(self.P(s), self.C, self.a, self.b, self.f(s), self.g(s), self.X, self.Y, self.eps(s), "sinkhorn")

    def lines(self, P, color=None, width: float = 0.6, classes: int = 6, tol: float = 2e-3):
        r"""A drawing function for the current plan's coupling lines on the plot ``P``.

        Atoms above ``tol`` times the largest are drawn, in ``classes`` opacity classes; the lines thin out as
        $\varepsilon$ falls."""
        def draw():
            CouplingLines(P, self.plan(), color=color, width=width, classes=classes, tol=tol)()
        draw.__name__ = "SinkhornLines"
        return draw


class KantorovichPotentials:
    r"""Kantorovich duality on a line, drawn for one-dimensional measures and the quadratic cost.

    For the cost $(x - y)^2$ the class draws, on the plot ``P``, the source potential $f$ (sky dots and a curve over
    the atoms $x_i$) and, for a spread of target atoms $y_j$, the parabolas $x \mapsto (x - y_j)^2 - g_j$ (violet,
    faint). Feasible potentials keep $f$ below every parabola; an optimal pair touches them exactly on the support
    of the plan.

    The gaps $C_{ij} - f_i - g_j$ on the plan's heaviest atoms are drawn as lilac bars; they close as Sinkhorn's
    $\varepsilon \to 0$. ``source`` is a :class:`SinkhornAnneal` (live) or a fixed OTPlan between 1D points.
    Potentials are defined only up to $(f + c, g - c)$; ``center=True`` shifts $f$ to weighted mean 0."""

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
        r"""The gaps $\lvert C_{ij} - f_i - g_j \rvert$ on the heaviest atoms of the current plan."""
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


# ---------------------------------------------------------------- 1D: quantile functions
class QuantileView:
    r"""Optimal transport on a line, seen through the quantile functions of two measures.

    The quantile functions $F^{-1}$ (sky) and $G^{-1}$ (violet) are drawn as step curves over $s \in [0, 1]$ on the
    plot ``P`` (horizontal axis $s$, vertical axis the value), with the region between them shaded. For $p = 1$ its
    area is $W_1$; in general the readout shows $W_p$, since the integral of $\lvert F^{-1} - G^{-1} \rvert^p$ is
    $W_p^p$.

    ``t`` (a Value) moves a lilac curve $(1 - t) F^{-1} + t\, G^{-1}$: the displacement interpolation, which in one
    dimension is the mixture of quantile functions ($t = 0$ the first measure, $t = 1$ the second)."""

    def __init__(self, P, x, y, a=None, b=None, p: float = 1, shade: bool = True, t: float = 0.0):
        self.P = P
        self.x, self.y = np.asarray(x, float).ravel(), np.asarray(y, float).ravel()
        self.a = np.full(len(self.x), 1 / len(self.x)) if a is None else np.asarray(a, float) / np.sum(a)
        self.b = np.full(len(self.y), 1 / len(self.y)) if b is None else np.asarray(b, float) / np.sum(b)
        self.p, self.shade = p, shade
        self.t = Value(float(t))
        ox, oy = np.argsort(self.x, kind="stable"), np.argsort(self.y, kind="stable")
        xs, ws, ys, vs = self.x[ox], self.a[ox], self.y[oy], self.b[oy]
        ca, cb = np.cumsum(ws), np.cumsum(vs)
        self.s = np.unique(np.r_[0.0, ca, cb].clip(0, 1))
        mid = 0.5 * (self.s[1:] + self.s[:-1])
        self.qx = xs[np.minimum(np.searchsorted(ca, mid), len(xs) - 1)]
        self.qy = ys[np.minimum(np.searchsorted(cb, mid), len(ys) - 1)]
        self.__name__ = "QuantileView"

    def to(self, t: float = 1.0, ease=None) -> Animation:
        return self.t.to(float(t), ease)

    def distance(self) -> float:
        """The exact $W_p$ distance from the quantile functions."""
        return float((np.diff(self.s) * np.abs(self.qx - self.qy) ** self.p).sum() ** (1 / self.p))

    def _steps(self, q):
        s = self.s
        xs = np.repeat(s, 2)[1:-1]
        ys = np.repeat(q, 2)
        return np.c_[self.P.X(xs), self.P.Y(ys)]

    def __call__(self):
        t = T()
        A, B = self._steps(self.qx), self._steps(self.qy)
        if self.shade:
            _draw.poly(np.vstack([A, B[::-1]]), closed=True, fill=t.lilac, stroke=None, opacity=22)
        _draw.poly(A, stroke=t.sky, width=1.6, fill=None)
        _draw.poly(B, stroke=t.violet, width=1.6, fill=None)
        u = float(self.t())
        if 0 < u < 1:
            _draw.poly(self._steps((1 - u) * self.qx + u * self.qy), stroke=t.lilac, width=1.3, fill=None,
                       dash=[3, 2])


# ---------------------------------------------------------------- Gaussians: the Brenier map
def ellipse_points(m, S, r: float = 1.0, n: int = 96) -> np.ndarray:
    r"""The ellipse of a 2D Gaussian at Mahalanobis radius ``r``, as ``n`` points (closed).

    The ellipse is $\{x : (x - m)^\top S^{-1} (x - m) = r^2\}$."""
    from .ot import sqrtm_psd
    th = np.linspace(0, 2 * np.pi, n + 1)
    return np.asarray(m, float) + r * np.c_[np.cos(th), np.sin(th)] @ sqrtm_psd(S).T


class GaussianBrenier:
    r"""The optimal transport map between two 2D Gaussians, with samples moving along the geodesic.

    For $\mathcal{N}(m_1, S_1) \to \mathcal{N}(m_2, S_2)$ the class draws, on the plot ``P``, the $1\sigma$ and
    $2\sigma$ ellipses of both laws (sky, violet) and ``n`` samples moved by the Brenier map $T(x) = A x + b$ ($A$
    symmetric positive definite) along McCann's interpolation $x_t = (1 - t) x + t\, T(x)$. It also draws the
    $2\sigma$ ellipse of the law of $x_t$ (lilac, dashed), which for the Brenier map is $\mathcal{N}(m_t, S_t)$ on
    the $W_2$ geodesic. Time convention: $t = 0$ is the source and $t = 1$ the target; ``t`` is a Value
    (``gb.to(1)``).

    ``map=(M, c)`` moves the samples by another affine map $x \mapsto M x + c$ that also pushes the source onto the
    target (one containing a rotation, say) to compare costs: ``gb.cost()`` is $\mathbb{E} \lvert T(x) - x \rvert^2$
    of the map in use (closed form) and ``gb.w2`` squared is the optimum. ``gb.empirical(k)`` matches $k$ samples
    exactly (the assignment problem) to $k$ independent samples of the target, giving an empirical plan that agrees
    with $T$ as $k$ grows."""

    def __init__(self, P, m1, S1, m2, S2, n: int = 400, seed=0, map=None, t: float = 0.0, r: float = 1.3,
                 ellipses: bool = True):
        from .ot import brenier_gaussian, w2_gaussian
        self.P = P
        self.m1, self.S1 = np.asarray(m1, float), np.asarray(S1, float)
        self.m2, self.S2 = np.asarray(m2, float), np.asarray(S2, float)
        self.A, self.b = brenier_gaussian(self.m1, self.S1, self.m2, self.S2)
        self.w2 = w2_gaussian(self.m1, self.S1, self.m2, self.S2)
        self.M, self.c = (self.A, self.b) if map is None else (np.asarray(map[0], float), np.asarray(map[1], float))
        from ._rng import substream
        self.z = substream(seed, "brenier").standard_normal((int(n), 2))
        self.x = self.m1 + self.z @ np.linalg.cholesky(self.S1).T
        self.t = Value(float(t))
        self.r, self.ellipses = r, ellipses
        self._emp = {}
        self.__name__ = "GaussianBrenier"

    def to(self, t: float = 1.0, ease=None) -> Animation:
        return self.t.to(float(t), ease)

    def use(self, map=None):
        """Switch the map that moves the samples; ``None`` restores the Brenier map."""
        self.M, self.c = (self.A, self.b) if map is None else (np.asarray(map[0], float), np.asarray(map[1], float))

    def cost(self) -> float:
        r"""The expected squared displacement of the map in use, in closed form.

        For $x \sim \mathcal{N}(m_1, S_1)$ and the map $x \mapsto M x + c$,

        $$ \mathbb{E} \lvert M x + c - x \rvert^2
        = \lvert (M - I) m_1 + c \rvert^2 + \operatorname{tr}\big( (M - I) S_1 (M - I)^\top \big). $$"""
        D = self.M - np.eye(2)
        d = D @ self.m1 + self.c
        return float(d @ d + np.trace(D @ self.S1 @ D.T))

    def positions(self, t=None) -> np.ndarray:
        t = float(self.t()) if t is None else float(t)
        return (1 - t) * self.x + t * (self.x @ self.M.T + self.c)

    def empirical(self, k: int = 200, seed=1):
        """Draw ``k`` source samples and the target samples the exact empirical plan sends them to, as ``(x, y)``."""
        if k not in self._emp:
            from ._rng import substream
            from .ot import ot_exact
            x = self.x[:k]
            y = self.m2 + substream(seed, "brenier-target").standard_normal((k, 2)) @ np.linalg.cholesky(self.S2).T
            plan = ot_exact(x, y)
            i, j, _ = plan.support()
            o = np.argsort(i)
            self._emp[k] = (x[i[o]], y[j[o]])
        return self._emp[k]

    def __call__(self):
        from ..sampling import clip_polyline
        from .bands import particles
        th = T()
        P = self.P
        box = (P.x0, P.y0, P.x0 + P.w, P.y0 + P.h)
        u = float(self.t())
        if self.ellipses:
            for m, S, col in ((self.m1, self.S1, th.sky), (self.m2, self.S2, th.violet)):
                runs = []
                for r in (1.0, 2.0):
                    E = ellipse_points(m, S, r)
                    runs += clip_polyline(np.c_[P.X(E[:, 0]), P.Y(E[:, 1])], box)
                _draw.multi(runs, stroke=col, width=0.9, fill=None, opacity=55)
            if 0 < u < 1:
                # the law of x_t: for the Brenier map the W₂ geodesic, for another map its own pushforward
                Mt = (1 - u) * np.eye(2) + u * self.M
                mt = (1 - u) * self.m1 + u * (self.M @ self.m1 + self.c)
                E = ellipse_points(mt, Mt @ self.S1 @ Mt.T, 2.0)
                _draw.multi(clip_polyline(np.c_[P.X(E[:, 0]), P.Y(E[:, 1])], box), stroke=th.lilac, width=1.1,
                            fill=None, dash=[3, 2])
        from ...anim.morphs import lerp_color
        particles(P, self.positions(u), r=self.r, color=lerp_color(th.sky, th.violet, float(np.clip(u, 0, 1))))
