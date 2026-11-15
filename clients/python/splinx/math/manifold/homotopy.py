r"""Homotopies of loops and primitives of closed forms, drawn as swept ribbons, ray integrals and the cube lemma.

Whether a closed form is exact depends on the shape of its domain, and the standard proofs build primitives by
integrating along homotopies. This module draws the ribbon a loop sweeps while it is deformed, where Stokes'
theorem gives

$$\int_{\gamma_1} \alpha - \int_{\gamma_0} \alpha = \int_{\text{ribbon}} d\alpha,$$

computes the potential of a closed 1-form on a star-shaped set by integrating along rays, and shows the three
stages of the cube lemma: column integrals, a correction that balances every column, and the antiderivative. The
2-form colours follow :mod:`splinx.math.manifold.forms`, where :func:`curl2` comes from.

    rib = mf.SweptRibbon(P, H, alpha); sx.add(rib); sx.play(rib.sweep(1))   # H(s, t) gives the loop at time t
    rib.difference() == rib.swept()                                           # Stokes on the ribbon (up to quadrature)
    F = mf.ray_potential(alpha, X, Y, centre=(0, 0))                          # alpha integrated along rays
    cube = mf.CubeLemma(P, f); sx.add(cube); sx.play(cube.to(1)); ...        # f with its column integrals, h, then u"""
from __future__ import annotations

import numpy as np

from ... import draw as _draw
from ...anim.timeline import Animation, Value
from ..theme import T
from .forms import curl2

__all__ = ["SweptRibbon", "ray_potential", "CubeLemma", "loop_integral"]


def loop_integral(alpha, pts) -> float:
    r"""The integral of a 1-form around a closed polyline, by the midpoint rule.

    Returns $\oint \alpha$ along ``pts`` $(n, 2)$, with the last point joined to the first. ``alpha(x, y)`` returns the
    two components $(a, b)$ of $\alpha = a\, dx + b\, dy$."""
    P = np.r_[pts, pts[:1]]
    mid = 0.5 * (P[1:] + P[:-1])
    d = np.diff(P, axis=0)
    a, b = alpha(mid[:, 0], mid[:, 1])
    return float(np.sum(np.asarray(a) * d[:, 0] + np.asarray(b) * d[:, 1]))


class SweptRibbon:
    r"""A drawing function for a homotopy of loops, showing the ribbon swept between the first loop and the current one.

    The homotopy $H(s, t)$ is drawn on the plot ``P``, with $s \in [0, 1)$ running round the loop and $t \in [0, 1]$
    the deformation. The region swept between $\gamma_0 = H(\cdot, 0)$ and $\gamma_t$ (``t``, a Value; :meth:`sweep`)
    is drawn as strips tinted by $d\alpha$ in ``pos`` or ``neg``, with opacity by size and by the sign of the sweep's
    orientation; $\gamma_0$ is faint and $\gamma_t$ in ink with an arrow.

    ``difference()`` returns $\int_{\gamma_t} \alpha - \int_{\gamma_0} \alpha$ and ``swept()`` returns

    $$\int_0^t \!\! \int_0^1 d\alpha(\partial_t H, \partial_s H)\, ds\, dt.$$

    The two agree: this is the homotopy formula for a 1-form, that is, Stokes' theorem on the ribbon."""

    def __init__(self, P, H, alpha, ns: int = 160, nt: int = 40, classes: int = 4, width: float = 1.8):
        self.P, self.H, self.alpha = P, H, alpha
        self.ns, self.nt, self.classes, self.width = int(ns), int(nt), int(classes), width
        self.t = Value(0.0)
        s = np.linspace(0, 1, ns, endpoint=False)
        ts = np.linspace(0, 1, nt + 1)
        S, TT = np.meshgrid(s, ts, indexing="ij")
        X, Y = H(S, TT)
        self.X, self.Y = np.asarray(X, float), np.asarray(Y, float)
        self.ts = ts
        self.__name__ = "SweptRibbon"

    def sweep(self, to: float = 1.0, ease=None) -> Animation:
        return self.t.to(float(to), ease)

    def loop(self, t: float):
        s = np.linspace(0, 1, self.ns, endpoint=False)
        x, y = self.H(s, np.full_like(s, t))
        return np.c_[np.asarray(x, float) * np.ones_like(s), np.asarray(y, float) * np.ones_like(s)]

    def difference(self, t: float | None = None) -> float:
        t = float(self.t()) if t is None else float(t)
        return loop_integral(self.alpha, self.loop(t)) - loop_integral(self.alpha, self.loop(0.0))

    def swept(self, t: float | None = None, n: int = 200, m: int = 60) -> float:
        t = float(self.t()) if t is None else float(t)
        if t <= 0:
            return 0.0
        s = (np.arange(n) + 0.5) / n
        tt = (np.arange(m) + 0.5) / m * t
        S, TT = np.meshgrid(s, tt, indexing="ij")
        h = 1e-5
        x, y = (np.asarray(a, float) for a in self.H(S, TT))
        xs = (np.asarray(self.H(S + h, TT)[0]) - self.H(S - h, TT)[0]) / (2 * h)
        ys = (np.asarray(self.H(S + h, TT)[1]) - self.H(S - h, TT)[1]) / (2 * h)
        xt = (np.asarray(self.H(S, TT + h)[0]) - self.H(S, TT - h)[0]) / (2 * h)
        yt = (np.asarray(self.H(S, TT + h)[1]) - self.H(S, TT - h)[1]) / (2 * h)
        # ∫ dα over the ribbon, oriented so that its boundary is γ_t − γ₀: the pullback is c · (x_t y_s − y_t x_s)
        c = curl2(self.alpha, x, y)
        return float(np.sum(c * (xt * ys - yt * xs)) / n / m * t)

    def __call__(self):
        th = T()
        P = self.P
        t = float(self.t())
        k = int(np.searchsorted(self.ts, t, side="right")) - 1
        polys, vals = [], []
        for j in range(min(k, self.nt)):
            t0, t1 = self.ts[j], min(self.ts[j + 1], t)
            if t1 <= t0:
                continue
            a = np.c_[self.X[:, j], self.Y[:, j]]
            b = self.loop(t1) if t1 < self.ts[j + 1] else np.c_[self.X[:, j + 1], self.Y[:, j + 1]]
            for i in range(0, self.ns, 4):
                i2 = min(i + 4, self.ns)
                idx = np.r_[np.arange(i, i2 + 1) % self.ns]
                q = np.r_[a[idx], b[idx][::-1]]
                polys.append(P.P(q[:, 0], q[:, 1]))
                m = q.mean(0)
                vals.append(float(curl2(self.alpha, np.array([m[0]]), np.array([m[1]]))[0]))
        if polys:
            vals = np.array(vals)
            vm = max(np.abs(vals).max(), 1e-12)
            cls = np.clip(np.ceil(np.abs(vals) / vm * self.classes), 1, self.classes).astype(int)
            for sign, col in ((1, th.pos), (-1, th.neg)):
                for c in range(1, self.classes + 1):
                    sel = [p for p, v, q in zip(polys, vals, cls) if q == c and (v >= 0) == (sign > 0)]
                    if sel:
                        _draw.multi(sel, True, fill=col, stroke=None, opacity=10 + 40 * c / self.classes)
        g0 = self.loop(0.0)
        _draw.poly(P.P(g0[:, 0], g0[:, 1]), True, fill=None, stroke=th.soft, width=1.0, dash=[3, 2])
        g = self.loop(t)
        Q = P.P(g[:, 0], g[:, 1])
        _draw.poly(Q, True, fill=None, stroke=th.ink, width=self.width)
        i = len(Q) // 3
        _draw.arrow(Q[i - 2], Q[i + 2], th.ink, 0.01, 7)


def ray_potential(alpha, X, Y, centre=(0.0, 0.0), n: int = 64) -> np.ndarray:
    r"""The potential of a closed 1-form on a star-shaped set, obtained by integrating along rays from a centre.

    With $c$ the ``centre`` it returns

    $$f(x) = \int_0^1 \alpha_{c + s(x - c)}(x - c)\, ds,$$

    computed by the midpoint rule with ``n`` nodes. Then $f(c) = 0$, and $df = \alpha$ wherever $\alpha$ is closed."""
    X, Y = np.asarray(X, float), np.asarray(Y, float)
    cx, cy = centre
    dx, dy = X - cx, Y - cy
    out = np.zeros_like(X)
    for s in (np.arange(n) + 0.5) / n:
        a, b = alpha(cx + s * dx, cy + s * dy)
        out += np.asarray(a) * dx + np.asarray(b) * dy
    return out / n


class CubeLemma:
    r"""A drawing function for the cube lemma, which finds a compactly supported primitive in three stages.

    The input is $f$ with $\int f = 0$, compactly supported in $(0, 1)^2$; a nonzero mean is removed with a bump first.
    It is shown on the plot ``P`` (window $[0, 1]^2$) as a raster in ``pos`` and ``neg``, in stages driven by
    ``stage`` (a Value; :meth:`to`).

    - From 0 to 1: $f$, with the column integrals $g(x) = \int_0^1 f(x, y)\, dy$ growing as bars under the square.
    - From 1 to 2: $f$ morphs into $h = f - g(x)\, e(y)$, where $e$ is a bump with $\int e = 1$; every column now
      integrates to $0$.
    - From 2 to 3: $u(x, y) = \int_0^y h(x, s)\, ds$ is built from the bottom up; it is compactly supported, with
      $\partial_y u = h$.

    The arrays ``f``, ``g``, ``h`` and ``u`` are kept on an $n \times n$ grid (``xs``, ``ys``)."""

    def __init__(self, P, f, n: int = 120, e=None, bar_height: float = 26.0, vmax=None):
        self.P = P
        self.xs = (np.arange(n) + 0.5) / n
        self.ys = (np.arange(n) + 0.5) / n
        X, Y = np.meshgrid(self.xs, self.ys, indexing="ij")     # [i, j] = (x_i, y_j)
        F = np.asarray(f(X, Y), float) * np.ones_like(X)
        F -= F.mean() * _bump01(X) * _bump01(Y) / (_bump01(X) * _bump01(Y)).mean() if abs(F.mean()) > 1e-12 else 0
        self.f = F
        self.g = F.mean(1)                                      # ∫₀¹ f(x, y) dy
        ev = _bump01(self.ys, 0.25, 0.75) if e is None else np.asarray(e(self.ys), float)
        ev = ev / ev.mean()
        self.h = F - self.g[:, None] * ev[None, :]
        self.u = np.cumsum(self.h, 1) / n
        self.vmax = float(vmax or max(np.abs(F).max(), 1e-12))
        self.umax = float(max(np.abs(self.u).max(), 1e-12))
        self.stage = Value(0.0)
        self.bar_height = bar_height
        self.__name__ = "CubeLemma"

    def to(self, s: float, ease=None) -> Animation:
        """Animate the stage to ``s``; the stages are described on the class."""
        return self.stage.to(float(s), ease)

    def _image(self, A, vmax):
        from ...anim.morphs import _rgb
        t = T()
        pos, neg, bg = (np.array(_rgb(c)) * 255 for c in (t.pos, t.neg, t.bg))
        v = np.clip(A / vmax, -1, 1).T[::-1]              # rows from the top (y high) down
        a = np.abs(v)[..., None] * 0.85
        col = np.where(v[..., None] >= 0, pos, neg)
        img = np.zeros(v.shape + (4,), np.uint8)
        img[..., :3] = np.clip(bg * (1 - a) + col * a, 0, 255)
        img[..., 3] = 255
        return img

    def __call__(self):
        t = T()
        P = self.P
        s = float(self.stage())
        x0, y0, w, hh = float(P.X(0)), float(P.Y(1)), float(P.X(1) - P.X(0)), float(P.Y(0) - P.Y(1))
        if s <= 2:
            u = float(np.clip(s - 1, 0, 1))
            A = (1 - u) * self.f + u * self.h
            _draw.image(self._image(A, self.vmax), x0, y0, w, hh, name="cube-f", smooth=True)
        else:
            k = int(np.clip(s - 2, 0, 1) * len(self.ys))
            U = np.zeros_like(self.u)
            U[:, :k] = self.u[:, :k]
            _draw.image(self._image(U, self.umax), x0, y0, w, hh, name="cube-u", smooth=True)
            if 0 < k < len(self.ys):
                yk = float(P.Y(self.ys[k]))
                _draw.line(x0, yk, x0 + w, yk, stroke=t.ink, width=0.8)
        _draw.rect(x0, y0, w, hh, fill=None, stroke=t.ink, width=0.8)
        # the column integrals under the square
        if s > 0:
            a = float(np.clip(s, 0, 1)) * (1 - float(np.clip(s - 1, 0, 1)))
            if a > 0:
                gm = max(np.abs(self.g).max(), 1e-12)
                base = y0 + hh + 6 + self.bar_height / 2
                pts = np.c_[P.X(self.xs), base - self.g / gm * self.bar_height / 2 * a]
                _draw.line(x0, base, x0 + w, base, stroke=t.soft, width=0.6)
                _draw.polyline(pts, stroke=t.ink, width=1.3)


def _bump01(x, a: float = 0.15, b: float = 0.85):
    from .bump import standard_bump
    x = np.asarray(x, float)
    return standard_bump((2 * x - (a + b)) / (b - a))
