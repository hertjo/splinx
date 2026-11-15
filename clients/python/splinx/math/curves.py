r"""Differential geometry of curves, from the Frenet–Serret frame of a space curve to geodesics on a surface.

This module computes the local geometry of curves and draws it: the Frenet–Serret frame, curvature and torsion of
a space curve, the osculating circle, evolutes and involutes of plane curves, and geodesics on a parametrised
surface. The frames are drawn in a 3D scene; plane results are arrays of points ready to draw on a plot.
Surfaces, forms and the Gauss map are in the subpackage ``splinx.math.manifold``.

    C = sm.SpaceCurve(lambda t: (np.cos(t), np.sin(t), 0.3 * t))   # any r(t) taking numpy arrays
    r, T, N, B = C.frame(t); C.curvature(t); C.torsion(t)
    sm.frenet_arrows(S, C, t, length=1.0)            # T, N, B as glowing arrows in a Scene3D
    centre, radius = sm.osculating_circle(f, t)      # f(t) returns (x, y) for a plane curve
    E = sm.evolute(f, ts); I = sm.involute(f, ts, t0)   # the centres of curvature; a string unwound from t0
    uv, xyz = sm.geodesic(X, (u0, v0), (du, dv), length=6.0)   # X(u, v) returns (x, y, z) arrays

Derivatives are numerical (central differences), so any formula works. Curvature and torsion are

$$\kappa = \frac{\lVert r' \times r''\rVert}{\lVert r'\rVert^3}, \qquad
\tau = \frac{(r' \times r'') \cdot r'''}{\lVert r' \times r''\rVert^2}.$$
"""
from __future__ import annotations

import numpy as np

from .. import draw as _draw
from .theme import math_theme

__all__ = ["SpaceCurve", "frenet_arrows", "osculating_circle", "evolute", "involute", "geodesic"]


def _d(f, t, k, h):
    """The $k$-th derivative ($k = 1, 2, 3$) of f at t by central differences."""
    if k == 1:
        return (f(t + h) - f(t - h)) / (2 * h)
    if k == 2:
        return (f(t + h) - 2 * f(t) + f(t - h)) / (h * h)
    return (f(t + 2 * h) - 2 * f(t + h) + 2 * f(t - h) - f(t - 2 * h)) / (2 * h ** 3)


class SpaceCurve:
    """A curve in space given by a formula, with its frame, curvature and torsion at any parameter.

    The curve is $r(t)$, where ``f(t)`` returns (x, y, z), numbers or arrays. It gives its frame, curvature and
    torsion at any $t$, and ``points(ts)``."""

    def __init__(self, f, h: float = 1e-3):
        self.f, self.h = f, float(h)

    def _r(self, t):
        return np.asarray(self.f(t), float)

    def points(self, ts) -> np.ndarray:
        """The curve's points at ``ts``: (len(ts), 3)."""
        ts = np.asarray(ts, float)
        return np.stack([np.broadcast_to(np.asarray(c, float), ts.shape) for c in self.f(ts)], -1)

    def derivatives(self, t):
        """$r'(t)$, $r''(t)$, $r'''(t)$."""
        h = self.h
        return tuple(_d(self._r, float(t), k, h * (3 if k == 3 else 1)) for k in (1, 2, 3))

    def frame(self, t):
        r"""The point and the Frenet–Serret frame at a parameter.

        Returns $(r, T, N, B)$ at $t$: the point and the unit tangent, principal normal and binormal ($N$ towards the
        centre of curvature, $B = T \times N$). Where the curve is straight ($\kappa = 0$), $N$ and $B$ are undefined
        and returned as zero vectors."""
        r = self._r(float(t))
        d1, d2, _ = self.derivatives(t)
        T = d1 / np.linalg.norm(d1)
        c = np.cross(d1, d2)
        nc = np.linalg.norm(c)
        if nc < 1e-12:
            return r, T, np.zeros(3), np.zeros(3)
        B = c / nc
        return r, T, np.cross(B, T), B

    def curvature(self, t) -> float:
        d1, d2, _ = self.derivatives(t)
        return float(np.linalg.norm(np.cross(d1, d2)) / np.linalg.norm(d1) ** 3)

    def torsion(self, t) -> float:
        d1, d2, d3 = self.derivatives(t)
        c = np.cross(d1, d2)
        n2 = c @ c
        return float(c @ d3 / n2) if n2 > 1e-18 else 0.0


def frenet_arrows(S, C: SpaceCurve, t, length: float = 1.0, w: float = 1.8, glow=True, labels: bool = True,
                  colors=None):
    """Draw the Frenet frame of a space curve at a parameter as three arrows in a 3D scene.

    The frame of curve ``C`` at ``t`` is drawn in the scene ``S``: $T$, $N$, $B$ as arrows ``length`` (data units)
    long from the curve's point, coloured ``colors`` (default sky, lilac, violet), with their letters."""
    th = math_theme()
    r, T, N, B = C.frame(t)
    cols = colors or (th.sky, th.lilac, th.violet)
    p0 = np.array(S.proj(*r)[:2], float)
    for vec, col, name in zip((T, N, B), cols, ("T", "N", "B")):
        if not np.any(vec):
            continue
        q = r + length * vec
        p1 = np.array(S.proj(*q)[:2], float)
        _draw.arrow(p0, p1, col, w, head=8, glow=glow)
        if labels:
            d = p1 - p0
            nd = np.linalg.norm(d) or 1.0
            _draw.tex(f"${name}$", *(p1 + d / nd * 12 + np.array([0, 5])), 15, col, "center")
    _draw.circle(*p0, 4, fill="#FFFFFF", stroke=None, glow={"color": cols[0], "size": 9})


# ---------------------------------------------------------------- plane curves
def _plane(f, t):
    return np.asarray(f(t), float)


def osculating_circle(f, t, h: float = 1e-3):
    r"""Find the osculating circle of a plane curve at a parameter.

    For the plane curve $f(t) = (x, y)$, returns ``(centre (2,), radius)`` at $t$; the radius is ``inf`` where the
    curve is straight ($\kappa = 0$). The centre is $r + N/\kappa$ with the signed curvature

    $$\kappa = \frac{x'y'' - y'x''}{\lVert r'\rVert^3}.$$"""
    t = float(t)
    r = _plane(f, t)
    d1 = _d(lambda s: _plane(f, s), t, 1, h)
    d2 = _d(lambda s: _plane(f, s), t, 2, h)
    k = (d1[0] * d2[1] - d1[1] * d2[0]) / np.linalg.norm(d1) ** 3
    if abs(k) < 1e-12:
        return r, float("inf")
    n = np.array([-d1[1], d1[0]]) / np.linalg.norm(d1)  # left normal: towards the centre when k > 0
    return r + n / k, float(1 / abs(k))


def evolute(f, ts, h: float = 1e-3) -> np.ndarray:
    r"""Compute the evolute of a plane curve, the locus of its centres of curvature.

    Returns the centres of curvature of $f$ at ``ts`` as an array (len, 2); rows where $\kappa = 0$ are NaN."""
    out = []
    for t in np.asarray(ts, float):
        c, rad = osculating_circle(f, t, h)
        out.append(c if np.isfinite(rad) else (np.nan, np.nan))
    return np.array(out)


def involute(f, ts, t0: float | None = None, samples: int = 2000) -> np.ndarray:
    """Compute an involute of a plane curve, traced by the end of a taut string unwound from it.

    The string is wound on the curve $f$ and unwound from ``t0`` (default ``ts[0]``); at $t$ it leaves the curve along
    its tangent with the length of arc from $t_0$ to $t$. Returns an array (len(ts), 2)."""
    ts = np.asarray(ts, float)
    t0 = ts[0] if t0 is None else float(t0)
    grid = np.linspace(min(t0, ts.min()), max(t0, ts.max()), samples)
    P = np.array([_plane(f, s) for s in grid])
    seg = np.r_[0.0, np.cumsum(np.linalg.norm(np.diff(P, axis=0), axis=1))]
    s0 = np.interp(t0, grid, seg)
    out = []
    for t in ts:
        r = _plane(f, t)
        d1 = _d(lambda s: _plane(f, s), t, 1, 1e-4)
        T = d1 / np.linalg.norm(d1)
        out.append(r - T * (np.interp(t, grid, seg) - s0))
    return np.array(out)


# ---------------------------------------------------------------- geodesics
def geodesic(X, start, direction, length: float = 5.0, steps: int = 600, h: float = 1e-4):
    r"""Trace a geodesic on a parametrised surface from a starting point in a given direction.

    The surface is $X(u, v) = (x, y, z)$. The geodesic starts at the parameters ``start`` $= (u, v)$ in the parameter
    direction ``direction`` $= (du, dv)$ and is ``length`` long, its speed normalised to 1 in space. It solves the
    geodesic equation

    $$\ddot u^k + \Gamma^k_{ij}\, \dot u^i \dot u^j = 0$$

    with Christoffel symbols from the numerical metric, by RK4. Returns ``(uv (steps + 1, 2), xyz (steps + 1, 3))``."""
    P = lambda u, v: np.asarray(X(u, v), float)  # noqa: E731

    def metric(u, v):
        Xu = (P(u + h, v) - P(u - h, v)) / (2 * h)
        Xv = (P(u, v + h) - P(u, v - h)) / (2 * h)
        return np.array([[Xu @ Xu, Xu @ Xv], [Xu @ Xv, Xv @ Xv]])

    def christoffel(u, v):
        g = metric(u, v)
        gi = np.linalg.inv(g)
        dg = [(metric(u + h, v) - metric(u - h, v)) / (2 * h), (metric(u, v + h) - metric(u, v - h)) / (2 * h)]
        G = np.zeros((2, 2, 2))
        for k in range(2):
            for i in range(2):
                for j in range(2):
                    G[k, i, j] = 0.5 * sum(gi[k, l] * (dg[i][l, j] + dg[j][l, i] - dg[l][i, j]) for l in range(2))
        return G

    def rhs(s):
        u, v, du, dv = s
        G = christoffel(u, v)
        d = np.array([du, dv])
        acc = -np.einsum("kij,i,j->k", G, d, d)
        return np.array([du, dv, acc[0], acc[1]])

    u0, v0 = map(float, start)
    d = np.asarray(direction, float)
    speed = np.sqrt(d @ metric(u0, v0) @ d)
    s = np.array([u0, v0, *(d / speed)])
    dt = float(length) / steps
    out = [s[:2].copy()]
    for _ in range(int(steps)):
        k1 = rhs(s)
        k2 = rhs(s + 0.5 * dt * k1)
        k3 = rhs(s + 0.5 * dt * k2)
        k4 = rhs(s + dt * k3)
        s = s + dt / 6 * (k1 + 2 * k2 + 2 * k3 + k4)
        out.append(s[:2].copy())
    uv = np.array(out)
    xyz = np.array([P(u, v) for u, v in uv])
    return uv, xyz
