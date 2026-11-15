r"""Parametrised surfaces with their metrics, and Riemannian metrics in the plane drawn as fields of ellipses.

Surfaces in space carry the metric induced from $\mathbb{R}^3$, and metrics in the plane can be drawn directly.
This module provides tori, spheres, Möbius bands and a peanut as parametrised surfaces, with their first
fundamental form, area density $\sqrt{EG - F^2}$, normals and frames carried along curves; ready for a Scene3D
and for the curvature of :mod:`splinx.math.manifold.gauss`. Metrics in the plane are drawn as fields of unit
ellipses (Tissot's indicatrix) and can be blended with a partition of unity from
:mod:`splinx.math.manifold.bump`.

    s = mf.ParamSurface.torus(R=1, r=0.4)          # also .sphere(r), .moebius(width), .peanut(), or your own f(u, v)
    X, Y, Z = s.grid(120, 48)                       # for Scene3D.surface (two_sided=... for the Moebius band)
    E, F, G = s.metric(U, V); s.area_density(U, V)  # first fundamental form and area density; s.area() integrates it
    s.normal(U, V); s.frame_along(curve_u, curve_v) # unit normals; a tangent frame carried along a curve
    mf.tissot(P, g, n=9)                            # g(x, y) gives 2 by 2 matrices; draws their unit ellipses
    mf.blend_metrics([g1, g2], pu_weights)          # weighted sum: still positive definite (a convex combination)

A blend of metrics $g_i$ with the weights $\rho_i$ of a partition of unity is $\sum_i \rho_i\, g_i$, positive
definite because it is a convex combination."""
from __future__ import annotations

import numpy as np

from ... import draw as _draw
from ..theme import T

__all__ = ["ParamSurface", "tissot", "blend_metrics", "metric_ellipse"]


class ParamSurface:
    r"""A parametrised surface in space, with its metric, area, normals and frames.

    The surface is $(u, v) \mapsto f(u, v) \in \mathbb{R}^3$ on $[u_0, u_1] \times [v_0, v_1]$; ``f`` takes arrays
    and returns ``(X, Y, Z)``. Derivatives are central differences with step ``h``. Constructors for the usual
    surfaces: :meth:`torus`, :meth:`sphere`, :meth:`moebius` and :meth:`peanut`."""

    def __init__(self, f, u_range, v_range, name: str = "surface", h: float = 1e-5, periodic=(False, False)):
        self.f, self.u_range, self.v_range, self.name, self.h = f, tuple(u_range), tuple(v_range), name, h
        self.periodic = periodic

    def __call__(self, U, V):
        return tuple(np.asarray(a, float) for a in self.f(np.asarray(U, float), np.asarray(V, float)))

    def params(self, nu: int = 120, nv: int = 48):
        u = np.linspace(*self.u_range, nu)
        v = np.linspace(*self.v_range, nv)
        return np.meshgrid(u, v, indexing="ij")

    def grid(self, nu: int = 120, nv: int = 48):
        """The surface sampled on a parameter grid, as arrays for :meth:`Scene3D.surface`.

        Returns ``(X, Y, Z)``, each of shape $(n_u, n_v)$."""
        return self(*self.params(nu, nv))

    def partials(self, U, V):
        h = self.h
        fu = (np.stack(self(U + h, V), -1) - np.stack(self(U - h, V), -1)) / (2 * h)
        fv = (np.stack(self(U, V + h), -1) - np.stack(self(U, V - h), -1)) / (2 * h)
        return fu, fv

    def metric(self, U, V):
        r"""The first fundamental form of the surface at the given parameters.

        Returns $(E, F, G) = (f_u \cdot f_u,\; f_u \cdot f_v,\; f_v \cdot f_v)$."""
        fu, fv = self.partials(U, V)
        return (fu * fu).sum(-1), (fu * fv).sum(-1), (fv * fv).sum(-1)

    def area_density(self, U, V):
        r"""The area density of the surface, the area of the image of a small parameter square per parameter area.

        Returns $\sqrt{EG - F^2} = \lvert f_u \times f_v \rvert$."""
        E, F, G = self.metric(U, V)
        return np.sqrt(np.maximum(E * G - F * F, 0.0))

    def area(self, nu: int = 400, nv: int = 200) -> float:
        r"""The area of the surface over its parameter rectangle, by the midpoint rule.

        Returns $\iint \sqrt{EG - F^2}\, du\, dv$."""
        du = (self.u_range[1] - self.u_range[0]) / nu
        dv = (self.v_range[1] - self.v_range[0]) / nv
        u = self.u_range[0] + du * (np.arange(nu) + 0.5)
        v = self.v_range[0] + dv * (np.arange(nv) + 0.5)
        U, V = np.meshgrid(u, v, indexing="ij")
        return float(self.area_density(U, V).sum() * du * dv)

    def normal(self, U, V):
        r"""The unit normal of the surface at the given parameters.

        Returns $\dfrac{f_u \times f_v}{\lvert f_u \times f_v \rvert}$, of shape $(\dots, 3)$."""
        fu, fv = self.partials(U, V)
        n = np.cross(fu, fv)
        return n / (np.linalg.norm(n, axis=-1, keepdims=True) + 1e-15)

    def frame_along(self, us, vs):
        r"""A tangent frame carried continuously along a curve in the parameter domain.

        The curve is $(u_k, v_k)$ = (``us[k]``, ``vs[k]``). The frame is $(e_1, e_2, n)$ with $e_1$ the unit tangent of
        the curve, $n$ chosen continuously (each step keeps the sign closer to the previous normal) and
        $e_2 = n \times e_1$. Returns ``(points, e1, e2, n)``, each of shape $(k, 3)$. Around the core of a Möbius band
        $n$ comes back as $-n$."""
        us, vs = np.asarray(us, float), np.asarray(vs, float)
        P = np.stack(self(us, vs), -1)
        N = self.normal(us, vs)
        for k in range(1, len(N)):
            if N[k] @ N[k - 1] < 0:
                N[k:] *= -1
        T1 = np.gradient(P, axis=0)
        T1 -= (T1 * N).sum(-1, keepdims=True) * N
        T1 /= np.linalg.norm(T1, axis=-1, keepdims=True) + 1e-15
        return P, T1, np.cross(N, T1), N

    # -- the usual surfaces
    @classmethod
    def torus(cls, R: float = 1.0, r: float = 0.4):
        def f(u, v):
            return ((R + r * np.cos(v)) * np.cos(u), (R + r * np.cos(v)) * np.sin(u), r * np.sin(v))
        return cls(f, (0, 2 * np.pi), (0, 2 * np.pi), "torus", periodic=(True, True))

    @classmethod
    def sphere(cls, r: float = 1.0):
        def f(u, v):
            return (r * np.sin(v) * np.cos(u), r * np.sin(v) * np.sin(u), r * np.cos(v))
        return cls(f, (0, 2 * np.pi), (1e-4, np.pi - 1e-4), "sphere", periodic=(True, False))

    @classmethod
    def moebius(cls, R: float = 1.0, width: float = 0.35):
        r"""The Möbius band around a core circle of radius ``R``.

        The parameter $u \in [0, 2\pi]$ runs around the core circle and $v \in [-\mathit{width}, \mathit{width}]$ across
        the band."""
        def f(u, v):
            return ((R + v * np.cos(u / 2)) * np.cos(u), (R + v * np.cos(u / 2)) * np.sin(u), v * np.sin(u / 2))
        return cls(f, (0, 2 * np.pi), (-width, width), "moebius")

    @classmethod
    def peanut(cls, a: float = 1.0, waist: float = 0.45):
        r"""A surface of revolution about the vertical axis, round at both ends and pinched in the middle.

        Its curvature is positive at the ends and negative at the waist. The parameter $u$ is the angle about the axis
        and $v \in (0, \pi)$ runs from the top."""
        def rho(v):
            return a * np.sin(v) * (1 - (1 - waist) * np.exp(-((v - np.pi / 2) / 0.45) ** 2))

        def f(u, v):
            r = rho(v)
            return (r * np.cos(u), r * np.sin(u), 1.6 * a * np.cos(v))
        return cls(f, (0, 2 * np.pi), (1e-4, np.pi - 1e-4), "peanut", periodic=(True, False))


# ---------------------------------------------------------------- metrics in the plane
def metric_ellipse(Gm, r: float = 1.0, n: int = 48) -> np.ndarray:
    r"""The ellipse of vectors of a given length for a positive definite 2 by 2 matrix, as points.

    For ``Gm`` $= G$ it returns $n$ points of $\{v : v^{\mathsf T} G v = r^2\}$ as an array $(n, 2)$, computed as
    $G^{-1/2}$ applied to the circle of radius $r$."""
    w, Q = np.linalg.eigh(np.asarray(Gm, float))
    th = np.linspace(0, 2 * np.pi, n)
    c = np.c_[np.cos(th), np.sin(th)] * r
    return (c / np.sqrt(w)) @ Q.T


def tissot(P, g, n: int = 9, r: float | None = None, color: str | None = None, width: float = 0.8,
           fill_opacity: float = 12, mask=None):
    r"""Draw Tissot's indicatrix of a metric on a plot, as a field of small ellipses.

    At an $n \times n$ grid of points ($n$ across the wider side) it draws the ellipse $\{v : g(v, v) = r^2\}$, where
    ``g(x, y)`` returns symmetric positive definite matrices $(\dots, 2, 2)$. The radius $r$ defaults to a third of a
    cell, so that the Euclidean metric gives circles of that radius. ``mask(x, y)`` says where to draw. The ellipses
    are drawn as two paths, fill and outline."""
    t = T()
    span = max(P.xb - P.xa, P.yb - P.ya)
    cell = span / n
    r = float(r if r is not None else cell / 3)
    xs = np.arange(P.xa + cell / 2, P.xb, cell)
    ys = np.arange(P.ya + cell / 2, P.yb, cell)
    X, Y = np.meshgrid(xs, ys)
    Gs = np.asarray(g(X, Y), float).reshape(-1, 2, 2)
    keep = np.ones(len(Gs), bool) if mask is None else np.asarray(mask(X, Y), bool).ravel()
    shapes = []
    for (x, y), Gm, k in zip(np.c_[X.ravel(), Y.ravel()], Gs, keep):
        if not k:
            continue
        e = metric_ellipse(Gm, r) + (x, y)
        shapes.append(P.P(e[:, 0], e[:, 1]))
    if shapes:
        c = color or t.pos
        if fill_opacity:
            _draw.multi(shapes, True, fill=c, stroke=None, opacity=fill_opacity)
        _draw.multi(shapes, True, fill=None, stroke=c, width=width)


def blend_metrics(metrics, weights):
    r"""Blend several metrics with weights, such as those of a partition of unity.

    Returns $\sum_i w_i\, g_i$ for ``metrics`` a list of arrays $g_i$ of shape $(\dots, 2, 2)$ (or $(\dots, d, d)$) and
    ``weights`` $(\dots, k)$. A convex combination of positive definite matrices is positive definite, so the blend
    is again a metric."""
    Wt = np.asarray(weights, float)
    out = 0.0
    for i, Gm in enumerate(metrics):
        out = out + Wt[..., i, None, None] * np.asarray(Gm, float)
    return out
