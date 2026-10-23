"""Curvature and the Gauss map: the Gaussian curvature of a parametrised surface (K = det dν, the area ratio of the
Gauss map), its total ∫K dA, patches of a surface with their normal images on the unit sphere, and the discrete
curvature of a triangle mesh (angle defects, whose sum is 2πχ exactly).

    K = mf.gauss_curvature(s, U, V)          # s a ParamSurface: (LN − M²)/(EG − F²)
    mf.total_curvature(s)                    # ∫K dA: 4π for a sphere, 0 for a torus
    pts, nrm = mf.normal_patch(s, u0, v0, du, dv, n=12)   # a patch and its image under ν on S²
    defect = mf.angle_defects(V, F); defect.sum() == 2π·mf.euler_characteristic(V, F)
"""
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
    """The Gaussian curvature of the parametrised surface ``s`` (a :class:`ParamSurface`) at (U, V):
    (LN − M²)/(EG − F²) with the second fundamental form L = f_uu·n, M = f_uv·n, N = f_vv·n. Independent of the
    normal's sign, and equal to det dν, the factor by which the Gauss map ν stretches area."""
    U, V = np.asarray(U, float), np.asarray(V, float)
    E, F, G = s.metric(U, V)
    n = s.normal(U, V)
    fuu, fuv, fvv = _second(s, U, V, h)
    L, M, N = (fuu * n).sum(-1), (fuv * n).sum(-1), (fvv * n).sum(-1)
    return (L * N - M * M) / np.maximum(E * G - F * F, 1e-300)


def total_curvature(s, nu: int = 400, nv: int = 200) -> float:
    """∫ K dA over the parameter rectangle (midpoint rule)."""
    du = (s.u_range[1] - s.u_range[0]) / nu
    dv = (s.v_range[1] - s.v_range[0]) / nv
    u = s.u_range[0] + du * (np.arange(nu) + 0.5)
    v = s.v_range[0] + dv * (np.arange(nv) + 0.5)
    U, V = np.meshgrid(u, v, indexing="ij")
    return float((gauss_curvature(s, U, V) * s.area_density(U, V)).sum() * du * dv)


def normal_patch(s, u0: float, v0: float, du: float, dv: float, n: int = 12):
    """A patch of ``s`` around (u0, v0) of parameter size du × dv, as a grid of points (n, n, 3), and its image under
    the Gauss map (the unit normals, (n, n, 3)). The image's area over the patch's area tends to |K|; it is traced
    the other way round where K < 0."""
    u = u0 + du * np.linspace(-0.5, 0.5, n)
    v = v0 + dv * np.linspace(-0.5, 0.5, n)
    U, V = np.meshgrid(u, v, indexing="ij")
    return np.stack(s(U, V), -1), s.normal(U, V)


def angle_defects(V, F) -> np.ndarray:
    """The discrete Gaussian curvature of a closed triangle mesh: 2π minus the angles at each vertex (vertices
    ``V`` (n, 3), faces ``F`` (m, 3)). Their sum is 2πχ for every closed mesh (discrete Gauss–Bonnet)."""
    V, F = np.asarray(V, float), np.asarray(F, int)
    out = np.full(len(V), 2 * np.pi)
    for k in range(3):
        a, b, c = V[F[:, k]], V[F[:, (k + 1) % 3]], V[F[:, (k + 2) % 3]]
        e1, e2 = b - a, c - a
        cosang = (e1 * e2).sum(-1) / (np.linalg.norm(e1, axis=-1) * np.linalg.norm(e2, axis=-1) + 1e-300)
        np.subtract.at(out, F[:, k], np.arccos(np.clip(cosang, -1, 1)))
    return out


def euler_characteristic(V, F) -> int:
    """V − E + F of a triangle mesh (edges counted once)."""
    F = np.asarray(F, int)
    e = np.sort(np.r_[F[:, [0, 1]], F[:, [1, 2]], F[:, [2, 0]]], axis=1)
    return int(len(V) - len(np.unique(e, axis=0)) + len(F))
