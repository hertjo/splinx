"""Matrices, transforms and a perspective camera for diagrams, all differentiable.

This module lets a diagram live in space. 3D points placed by the optimiser are projected to the page, so a
tetrahedron, a parallelepiped or a surface patch is drawn in perspective, and 2D constraints (no overlaps, fat
angles) push back on the 3D coordinates. Diagram programs call these functions by name. All are differentiable
(see :mod:`splinx.diagram.ad`); matrices are lists of rows.

    model = lookAt(eye, center, up)          proj = perspective(fovy, aspect)      view = [x, y, width, height]
    p2 = project(p3, model, proj, view)      ps = projectList([p, q, r], model, proj, view)

Names, arguments and conventions follow the usual look-at, perspective and project matrices of computer
graphics.
"""
from __future__ import annotations

import math

import numpy as np

from . import ad

__all__ = ["FUNCTIONS"]


def _v(x) -> ad.Var:
    if isinstance(x, (list, tuple)):
        return ad.stack([_v(c) for c in x])
    return ad.lift(x)


def _rows(rows) -> ad.Var:
    return _v(rows)


def _cross3(u, v):
    u, v = _v(u), _v(v)
    return ad.stack([u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]])


def _unit(v):
    v = _v(v)
    return v / ad.norm(v)


def identity(n):
    return ad.lift(np.eye(int(float(ad.lift(n).value))))


def diagonal(v):
    v = _v(v)
    n = len(v.value)
    return ad.stack([ad.stack([v[i] if i == j else ad.lift(0.0) for j in range(n)]) for i in range(n)])


def trace(A):
    A = _rows(A)
    out = A[0, 0]
    for i in range(1, len(A.value)):
        out = out + A[i, i]
    return out


def determinant(A):
    A = _rows(A)
    n = len(A.value)
    if n == 2:
        return A[0, 0] * A[1, 1] - A[0, 1] * A[1, 0]
    if n == 3:
        return ad.dot(A[0], _cross3(A[1], A[2]))
    raise ValueError("determinant: a 2×2 or 3×3 matrix")


def inverse(A):
    r"""The inverse $A^{-1}$; its gradient is $-A^{-\top} G A^{-\top}$."""
    A = _rows(A)
    Ai = np.linalg.inv(A.value)
    return ad.Var(Ai, [(A, lambda g: -Ai.T @ np.asarray(g) @ Ai.T)])


def outerProduct(u, v):
    u, v = _v(u), _v(v)
    return ad.matmul(ad.Var(u.value[:, None], [(u, lambda g: g[:, 0])]),
                     ad.Var(v.value[None, :], [(v, lambda g: g[0])]))


def crossProductMatrix(v):
    v = _v(v)
    z = ad.lift(0.0)
    return ad.stack([ad.stack([z, -v[2], v[1]]), ad.stack([v[2], z, -v[0]]), ad.stack([-v[1], v[0], z])])


def mul(m, v):
    return ad.matmul(_rows(m), _v(v))


def matrix(a, b, c, d, e, f):
    r"""The $3 \times 3$ homogeneous matrix of the 2D transform with rows (a c e), (b d f), (0 0 1), as SVG's
    ``matrix()``."""
    return _rows([[a, c, e], [b, d, f], [0.0, 0.0, 1.0]])


def matrix3d(*m):
    return ad.stack([ad.stack([_v(m[4 * j + i]) for j in range(4)]) for i in range(4)])


def rotate2d(theta):
    t = _v(theta)
    return ad.stack([ad.stack([ad.cos(t), -ad.sin(t)]), ad.stack([ad.sin(t), ad.cos(t)])])


def rotate(theta, x=0.0, y=0.0):
    r"""A 2D rotation by ``theta`` about (x, y), as a homogeneous $3 \times 3$ matrix."""
    R = rotate2d(theta)
    c = _v([x, y])
    t = c - ad.matmul(R, c)
    return ad.stack([ad.stack([R[0, 0], R[0, 1], t[0]]), ad.stack([R[1, 0], R[1, 1], t[1]]), _v([0.0, 0.0, 1.0])])


def scale2d(sx, sy):
    return diagonal([sx, sy])


def scale(sx, sy=None):
    return diagonal([sx, sx if sy is None else sy, 1.0])


def translate(x, y=0.0):
    return _rows([[1.0, 0.0, x], [0.0, 1.0, y], [0.0, 0.0, 1.0]])


def shear2d(u, v):
    return ad.lift(np.eye(2)) + outerProduct(u, v)


def rotate3d(theta, v):
    """The rotation by ``theta`` about the unit axis ``v`` (Rodrigues' formula)."""
    t = _v(theta)
    K = crossProductMatrix(v)
    return ad.lift(np.eye(3)) + K * ad.sin(t) + ad.matmul(K, K) * (1 - ad.cos(t))


def toHomogeneousMatrix(A):
    A = _rows(A)
    n = len(A.value)
    rows = [ad.concat([A[i], ad.lift(np.zeros(1))]) for i in range(n)]
    rows.append(ad.lift(np.r_[np.zeros(n), 1.0]))
    return ad.stack(rows)


def rotate3dh(theta, v):
    return toHomogeneousMatrix(rotate3d(theta, v))


def scale3d(sx, sy, sz):
    return diagonal([sx, sy, sz])


def scale3dh(sx, sy, sz):
    return diagonal([sx, sy, sz, 1.0])


def translate3dh(x, y, z):
    return _rows([[1.0, 0.0, 0.0, x], [0.0, 1.0, 0.0, y], [0.0, 0.0, 1.0, z], [0.0, 0.0, 0.0, 1.0]])


def toHomogeneous(p):
    return ad.concat([_v(p), ad.lift(np.ones(1))])


def fromHomogeneous(q):
    q = _v(q)
    n = len(q.value)
    return q[:n - 1] / q[n - 1]


def toHomogeneousList(ps):
    return [toHomogeneous(p) for p in ps]


def fromHomogeneousList(qs):
    return [fromHomogeneous(q) for q in qs]


def matrixMultiplyList(A, V):
    A = _rows(A)
    return [ad.matmul(A, _v(v)) for v in V]


def lookAt(eye, center, up):
    """The model-view matrix of a camera at ``eye`` looking at ``center`` ."""
    eye = _v(eye)
    f = _unit(_v(center) - eye)
    s = _unit(_cross3(f, up))
    u = _cross3(s, f)
    zero = ad.lift(0.0)
    M = ad.stack([ad.concat([s, ad.stack([zero])]), ad.concat([u, ad.stack([zero])]),
                  ad.concat([-f, ad.stack([zero])]), ad.lift(np.array([0.0, 0.0, 0.0, 1.0]))])
    T = ad.stack([ad.lift(np.array([1.0, 0, 0])), ad.lift(np.array([0, 1.0, 0])), ad.lift(np.array([0, 0, 1.0])),
                  -eye])   # columns of the translation by −eye, transposed below
    T4 = ad.concat([T.T, ad.lift(np.array([[0.0, 0.0, 0.0, 1.0]]))])
    return ad.matmul(M, T4)


def perspective(fovy, aspect, zNear=0.1, zFar=100.0):
    """The projection matrix of a camera with vertical field of view ``fovy`` in degrees."""
    fovy, aspect, n, fz = _v(fovy), _v(aspect), _v(zNear), _v(zFar)
    c = 1 / (ad.sin(fovy * (math.pi / 360)) / ad.cos(fovy * (math.pi / 360)))
    z = ad.lift(0.0)
    return ad.stack([ad.stack([c / aspect, z, z, z]), ad.stack([z, -c, z, z]),
                     ad.stack([z, z, -(fz + n) / (fz - n), 2 * n * fz / (fz - n)]),
                     ad.stack([z, z, ad.lift(-1.0), z])])


def ortho(Left, Right, Bottom, Top, zNear, zFar):
    L, R, B, T, n, f = (_v(x) for x in (Left, Right, Bottom, Top, zNear, zFar))
    z = ad.lift(0.0)
    return ad.stack([ad.stack([2 / (R - L), z, z, (R + L) / (L - R)]),
                     ad.stack([z, 2 / (T - B), z, (T + B) / (B - T)]),
                     ad.stack([z, z, -2 / (f - n), (f + n) / (n - f)]),
                     ad.lift(np.array([0.0, 0.0, 0.0, 1.0]))])


def projectDepth(p, model, proj, view):
    """Window coordinates (x, y, depth) of the 3D point ``p``."""
    q = ad.matmul(_rows(proj), ad.matmul(_rows(model), toHomogeneous(p)))
    r = q[0:3] / q[3] * 0.5 + 0.5
    view = _v(view)
    return ad.stack([r[0] * view[2] + view[0], r[1] * view[3] + view[1], r[2]])


def project(p, model, proj, view):
    return projectDepth(p, model, proj, view)[0:2]


def projectList(ps, model, proj, view):
    r"""Every 3D point of ``ps`` projected at once, as an $n \times 2$ array."""
    P = _v(ps) if not isinstance(ps, ad.Var) else ps
    n = len(P.value)
    H = ad.concat([P.T, ad.lift(np.ones((1, n)))])                  # 4 × n
    Q = ad.matmul(_rows(proj), ad.matmul(_rows(model), H))
    w = Q[3]
    view = _v(view)
    x = (Q[0] / w * 0.5 + 0.5) * view[2] + view[0]
    y = (Q[1] / w * 0.5 + 0.5) * view[3] + view[1]
    return ad.stack([x, y]).T


def cross(u, v):
    return _cross3(u, v)


FUNCTIONS = {f.__name__: f for f in (
    identity, diagonal, trace, determinant, inverse, outerProduct, crossProductMatrix, mul, matrix, matrix3d,
    rotate2d, rotate, scale2d, scale, translate, shear2d, rotate3d, toHomogeneousMatrix, rotate3dh, scale3d,
    scale3dh, translate3dh, toHomogeneous, fromHomogeneous, toHomogeneousList, fromHomogeneousList,
    matrixMultiplyList, lookAt, perspective, ortho, project, projectDepth, projectList, cross)}
