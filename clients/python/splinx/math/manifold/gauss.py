r"""Gaussian curvature, the Gauss map and the discrete curvature of triangle meshes.

Gaussian curvature measures how fast the unit normal turns: it equals $K = \det d\nu$, the factor by which the
Gauss map $\nu$ stretches area. This module computes $K$ on a parametrised surface from
:mod:`splinx.math.manifold.surfaces`, its total $\int K \, dA$, small patches together with their normal images on
the unit sphere, and the discrete curvature of a closed triangle mesh as angle defects. The defects sum to
$2\pi\chi$ exactly, the discrete form of the Gauss–Bonnet theorem.

    K = mf.gauss_curvature(s, U, V)          # s a ParamSurface: from the two fundamental forms
    mf.total_curvature(s)                    # 4 pi for a sphere, 0 for a torus
    pts, nrm = mf.normal_patch(s, u0, v0, du, dv, n=12)   # a patch and its image on the sphere under the Gauss map
    defect = mf.angle_defects(V, F)          # sums to 2 pi times mf.euler_characteristic(V, F)"""
from __future__ import annotations

import numpy as np

__all__ = ["gauss_curvature", "total_curvature", "normal_patch", "angle_defects", "euler_characteristic"]


def _second(s, U, V, h):
    def P(u, v):
        return np.stack(s(u, v), -1)
    fuu = (P(U + h, V) - 2 * P(U, V) + P(U - h, V)) / h ** 2
    fvv = (P(U, V + h) - 2 * P(U, V) + P(U, V - h)) / h ** 2
    fuv = (P(U + h, V + h) - P(U + h, V - h) - P(U - h, V + h) + P(U - h, V - h)) / (4 * h * h)
    return fuu, fuv, fvv


def gauss_curvature(s, U, V, h: float = 1e-4) -> np.ndarray:
    r"""The Gaussian curvature of a parametrised surface at the given parameters.

    For the :class:`ParamSurface` ``s`` at (``U``, ``V``) it returns

    $$K = \frac{LN - M^2}{EG - F^2},$$

    with the first fundamental form $E, F, G$ and the second fundamental form $L = f_{uu} \cdot n$,
    $M = f_{uv} \cdot n$, $N = f_{vv} \cdot n$, the second derivatives taken by finite differences of step ``h``. The
    value does not depend on the sign of the normal, and equals $\det d\nu$, the factor by which the Gauss map $\nu$
    stretches area."""
    U, V = np.asarray(U, float), np.asarray(V, float)
    E, F, G = s.metric(U, V)
    n = s.normal(U, V)
    fuu, fuv, fvv = _second(s, U, V, h)
    L, M, N = (fuu * n).sum(-1), (fuv * n).sum(-1), (fvv * n).sum(-1)
    return (L * N - M * M) / np.maximum(E * G - F * F, 1e-300)


def total_curvature(s, nu: int = 400, nv: int = 200) -> float:
    r"""The total Gaussian curvature of a parametrised surface over its parameter rectangle.

    Returns $\int K \, dA$ by the midpoint rule on an ``nu`` by ``nv`` grid; it is $4\pi$ for a sphere and $0$ for a
    torus."""
    du = (s.u_range[1] - s.u_range[0]) / nu
    dv = (s.v_range[1] - s.v_range[0]) / nv
    u = s.u_range[0] + du * (np.arange(nu) + 0.5)
    v = s.v_range[0] + dv * (np.arange(nv) + 0.5)
    U, V = np.meshgrid(u, v, indexing="ij")
    return float((gauss_curvature(s, U, V) * s.area_density(U, V)).sum() * du * dv)


def normal_patch(s, u0: float, v0: float, du: float, dv: float, n: int = 12):
    r"""A small patch of a surface together with its image under the Gauss map.

    The patch of ``s`` around $(u_0, v_0)$ has parameter size $du \times dv$ and is returned as a grid of points
    $(n, n, 3)$, together with its image under the Gauss map, the unit normals $(n, n, 3)$. As the patch shrinks, the
    ratio of the image's area to the patch's area tends to $\lvert K \rvert$; the image is traced the other way round
    where $K < 0$."""
    u = u0 + du * np.linspace(-0.5, 0.5, n)
    v = v0 + dv * np.linspace(-0.5, 0.5, n)
    U, V = np.meshgrid(u, v, indexing="ij")
    return np.stack(s(U, V), -1), s.normal(U, V)


def angle_defects(V, F) -> np.ndarray:
    r"""The discrete Gaussian curvature of a closed triangle mesh, as the angle defect at each vertex.

    For vertices ``V`` $(n, 3)$ and faces ``F`` $(m, 3)$ the defect at vertex $v$ is

    $$\delta_v = 2\pi - \sum_{\text{faces at } v} \theta_v,$$

    where $\theta_v$ are the corner angles at $v$. For every closed mesh $\sum_v \delta_v = 2\pi\chi$, the discrete
    Gauss–Bonnet theorem."""
    V, F = np.asarray(V, float), np.asarray(F, int)
    out = np.full(len(V), 2 * np.pi)
    for k in range(3):
        a, b, c = V[F[:, k]], V[F[:, (k + 1) % 3]], V[F[:, (k + 2) % 3]]
        e1, e2 = b - a, c - a
        cosang = (e1 * e2).sum(-1) / (np.linalg.norm(e1, axis=-1) * np.linalg.norm(e2, axis=-1) + 1e-300)
        np.subtract.at(out, F[:, k], np.arccos(np.clip(cosang, -1, 1)))
    return out


def euler_characteristic(V, F) -> int:
    r"""The Euler characteristic of a triangle mesh, with each edge counted once.

    Returns $\chi = V - E + F$ for the vertices, the distinct edges and the faces."""
    F = np.asarray(F, int)
    e = np.sort(np.r_[F[:, [0, 1]], F[:, [1, 2]], F[:, [2, 0]]], axis=1)
    return int(len(V) - len(np.unique(e, axis=0)) + len(F))
