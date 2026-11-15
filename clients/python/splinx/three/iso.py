r"""Isosurfaces of scalar fields sampled on regular grids, as closed triangle meshes.

A scalar field sampled on a grid (``Grid``) is cut at one of its levels into a triangle mesh (``Mesh``). Use it to
draw implicit surfaces, density contours of a molecule or a simulation, or any level set
$\{\, p \in \mathbb{R}^3 : f(p) = c \,\}$. The meshes feed :func:`~splinx.three.model` as live solids and
:class:`~splinx.three.Scene3D` as shaded surfaces. Everything is numpy only and vectorised (no loop over voxels):

    g = sx.Grid.of(lambda X, Y, Z: X**2 + Y**2 + Z**2, lo=(-2, -2, -2), hi=(2, 2, 2), spacing=0.1)
    m = g.isosurface(1.0, inside="below")       # the unit sphere: area near four pi, volume near four thirds of pi
    m = m.decimate(2000)                        # at most 2000 triangles
    m.V, m.F, m.N                               # vertices, triangles (outward, counter-clockwise), unit normals

The surface is cut out of the grid by marching tetrahedra: every cube split into six tetrahedra along its main
diagonal (the same split in every cube, so neighbours agree on their shared faces), each tetrahedron cut by one
triangle or a quad. The result is a closed, consistently oriented 2-manifold (``m.is_watertight()``) whenever the
level set stays inside the grid; ``closed=True`` (the default) pads the grid so it always does. ``smooth`` relaxes
the vertices (Taubin, no shrinking) and puts them back on the level, and normals come from the field's gradient, so
the surface shades smoothly at any resolution.
"""
from __future__ import annotations

import numpy as np

__all__ = ["Grid", "Mesh", "isosurface"]

# the cube's corners, and its split into six tetrahedra around the diagonal 0–6
_CORNERS = np.array([(0, 0, 0), (1, 0, 0), (1, 1, 0), (0, 1, 0), (0, 0, 1), (1, 0, 1), (1, 1, 1), (0, 1, 1)])
_TETS = np.array([(0, 1, 2, 6), (0, 2, 3, 6), (0, 3, 7, 6), (0, 7, 4, 6), (0, 4, 5, 6), (0, 5, 1, 6)])


def _cases():
    """For each of the 16 inside/outside patterns of a tetrahedron: up to two triangles, each three edges (pairs of
    its corners), and whether each triangle is there."""
    tri = np.zeros((16, 2, 3, 2), int)
    ok = np.zeros((16, 2), bool)
    for code in range(1, 15):
        ins = [i for i in range(4) if code >> i & 1]
        out = [i for i in range(4) if not code >> i & 1]
        if len(ins) in (1, 3):
            a = ins[0] if len(ins) == 1 else out[0]
            o = [i for i in range(4) if i != a]
            tri[code, 0] = [(a, o[0]), (a, o[1]), (a, o[2])]
            ok[code, 0] = True
        else:
            (a, b), (c, d) = ins, out
            tri[code, 0] = [(a, c), (a, d), (b, d)]
            tri[code, 1] = [(a, c), (b, d), (b, c)]
            ok[code] = True
    return tri, ok


_CASE_TRI, _CASE_OK = _cases()


# ---------------------------------------------------------------- the mesh
class Mesh:
    """A triangle mesh with vertices, oriented triangles and outward unit normals.

    ``V`` holds the (n, 3) vertices, ``F`` the (m, 3) triangles (counter-clockwise seen from outside) and ``N`` the
    (n, 3) outward unit normals. ``grid`` / ``level``: the field it was cut from, when it was (normals and
    smoothing then use the field)."""

    def __init__(self, V, F, N=None, grid: "Grid | None" = None, level: float | None = None, sign: float = 1.0):
        self.V = np.asarray(V, float).reshape(-1, 3)
        self.F = np.asarray(F, np.int64).reshape(-1, 3)
        self.grid, self.level, self.sign = grid, level, float(sign)
        self._N = None if N is None else np.asarray(N, float)

    def __len__(self):
        return len(self.F)

    def __repr__(self):
        return f"Mesh({len(self.V)} vertices, {len(self.F)} triangles)"

    # -------------------------------------------------------- measures
    def _cross(self):
        A, B, C = self.V[self.F[:, 0]], self.V[self.F[:, 1]], self.V[self.F[:, 2]]
        return np.cross(B - A, C - A), A

    def area(self) -> float:
        """The surface area."""
        if not len(self.F):
            return 0.0
        return float(0.5 * np.linalg.norm(self._cross()[0], axis=1).sum())

    def volume(self) -> float:
        """The enclosed volume (closed, outward-oriented meshes; signed)."""
        if not len(self.F):
            return 0.0
        X, A = self._cross()
        return float(np.einsum("ij,ij->", X, A) / 6.0)

    def edges(self) -> np.ndarray:
        """(E, 2) the undirected edges, each once (lower index first)."""
        e = self.F[:, [0, 1, 1, 2, 2, 0]].reshape(-1, 2)
        n = np.int64(len(self.V))
        k = np.unique(np.minimum(e[:, 0], e[:, 1]) * n + np.maximum(e[:, 0], e[:, 1]))
        return np.stack([k // n, k % n], 1)

    def is_watertight(self) -> bool:
        """Every edge shared by exactly two triangles, running opposite ways in them (closed and consistently
        oriented)."""
        if not len(self.F):
            return False
        h = self.F[:, [0, 1, 1, 2, 2, 0]].reshape(-1, 2)
        n = int(self.F.max()) + 1
        fwd = h[:, 0] * n + h[:, 1]
        rev = h[:, 1] * n + h[:, 0]
        u, c = np.unique(fwd, return_counts=True)
        if (c != 1).any():
            return False
        return bool(np.isin(rev, u, assume_unique=False).all())

    def boundary(self) -> np.ndarray:
        """Directed edges (k, 2) no other triangle shares the other way (none for a watertight mesh); kept."""
        if getattr(self, "_boundary", None) is None:
            self._boundary = boundary(self.F, len(self.V))
        return self._boundary

    def bounds(self):
        """(lo, hi): the bounding box."""
        return self.V.min(0), self.V.max(0)

    # -------------------------------------------------------- normals
    @property
    def N(self) -> np.ndarray:
        if self._N is None or len(self._N) != len(self.V):
            self._N = self._normals()
        return self._N

    @N.setter
    def N(self, value):
        self._N = None if value is None else np.asarray(value, float)

    def _normals(self):
        if self.grid is not None and len(self.V):
            g = self.grid.gradient(self.V) * -self.sign
            n = np.linalg.norm(g, axis=1, keepdims=True)
            ok = n[:, 0] > 1e-12
            out = self._face_normals()
            out[ok] = g[ok] / n[ok]
            return out
        return self._face_normals()

    def _face_normals(self):
        """Area-weighted vertex normals."""
        N = np.zeros_like(self.V)
        if len(self.F):
            X, _ = self._cross()
            f = self.F.T.ravel()
            Xr = np.tile(X, (3, 1))
            N = np.stack([np.bincount(f, Xr[:, i], minlength=len(self.V)) for i in range(3)], 1)
        n = np.linalg.norm(N, axis=1, keepdims=True)
        return N / np.maximum(n, 1e-30)

    # -------------------------------------------------------- shape
    def smooth(self, iterations: int = 6, lam: float = 0.5, mu: float = -0.53, project: bool = True) -> "Mesh":
        r"""Relax the vertices (Taubin's $\lambda | \mu$ smoothing: evens the triangles without shrinking) and, cut from a
        field, put them back on its level (``project``). Returns a new mesh."""
        V = self.V.copy()
        if not len(self.F) or iterations <= 0:
            return Mesh(V, self.F, None, self.grid, self.level, self.sign)
        E = self.edges()
        deg = np.bincount(E.ravel(), minlength=len(V)).astype(float)[:, None]
        deg = np.maximum(deg, 1.0)

        a, b = np.r_[E[:, 0], E[:, 1]], np.r_[E[:, 1], E[:, 0]]

        def avg(P):
            return np.stack([np.bincount(a, P[b, i], minlength=len(P)) for i in range(3)], 1) / deg

        for _ in range(int(iterations)):
            V += lam * (avg(V) - V)
            V += mu * (avg(V) - V)
        m = Mesh(V, self.F, None, self.grid, self.level, self.sign)
        if project and self.grid is not None and self.level is not None:
            m.V = self.grid.project(m.V, self.level)
        return m

    def decimate(self, target: int) -> "Mesh":
        """At most ``target`` triangles: vertices merged on a grid of cells (vertex clustering), the cell size
        found by bisection so the mesh keeps as many triangles as it may. Triangles that collapse go; the rest keep
        their orientation. Returns a new mesh (itself when it is small enough)."""
        target = int(target)
        if len(self.F) <= target:
            return self
        lo, hi = self.bounds()
        ext = float(np.max(hi - lo)) or 1.0
        a, b = ext * 1e-4, ext  # cell sizes: a keeps everything, b almost nothing
        best = None
        for _ in range(22):
            c = np.sqrt(a * b)
            m = self._cluster(c, lo)
            if len(m.F) <= target:
                best, b = m, c
            else:
                a = c
            if best is not None and len(best.F) >= 0.97 * target:
                break
        return best if best is not None else self._cluster(b, lo)

    def _cluster(self, c, lo) -> "Mesh":
        key = np.floor((self.V - lo) / c).astype(np.int64)
        _, lab = np.unique(key, axis=0, return_inverse=True)
        lab = lab.ravel()
        k = int(lab.max()) + 1
        w = np.bincount(lab, minlength=k).astype(float)[:, None]
        V = np.stack([np.bincount(lab, self.V[:, i], minlength=k) for i in range(3)], 1) / w
        F = lab[self.F]
        F = F[(F[:, 0] != F[:, 1]) & (F[:, 1] != F[:, 2]) & (F[:, 2] != F[:, 0])]
        if len(F):  # one of each triangle; a triangle and its reverse (a fin where a thin part closed) both go
            r = np.argmin(F, axis=1)
            Fr = np.take_along_axis(F, (r[:, None] + np.arange(3)) % 3, 1)
            kk = np.int64(k)
            fwd = (Fr[:, 0] * kk + Fr[:, 1]) * kk + Fr[:, 2]
            rev = (Fr[:, 0] * kk + Fr[:, 2]) * kk + Fr[:, 1]
            _, first = np.unique(fwd, return_index=True)
            keep = np.zeros(len(Fr), bool)
            keep[first] = True
            keep &= ~np.isin(fwd, rev)
            F = Fr[keep]
        used = np.zeros(k, bool)
        used[F.ravel()] = True
        remap = np.cumsum(used) - 1
        m = Mesh(V[used], remap[F], None, self.grid, self.level, self.sign)
        if self.grid is not None and self.level is not None:
            m.V = self.grid.project(m.V, self.level)
        else:  # normals: the merged vertices' own, averaged
            N = np.stack([np.bincount(lab, self.N[:, i], minlength=k) for i in range(3)], 1)[used]
            m.N = N / np.maximum(np.linalg.norm(N, axis=1, keepdims=True), 1e-30)
        return m

    def components(self) -> np.ndarray:
        """(m,) which connected piece each triangle belongs to (0, 1, …; largest pieces first)."""
        n = len(self.V)
        if not len(self.F):
            return np.zeros(0, int)
        E = self.edges()
        lab = np.arange(n)
        while True:
            old = lab
            m = np.minimum(lab[E[:, 0]], lab[E[:, 1]])
            lab = lab.copy()
            np.minimum.at(lab, E[:, 0], m)
            np.minimum.at(lab, E[:, 1], m)
            for _ in range(4):  # pointer jumping: whole chains at once
                lab = lab[lab]
            if np.array_equal(lab, old):
                break
        f = lab[self.F[:, 0]]
        u, inv, cnt = np.unique(f, return_inverse=True, return_counts=True)
        order = np.argsort(-cnt, kind="stable")
        rank = np.empty_like(order)
        rank[order] = np.arange(len(order))
        return rank[inv.ravel()]

    def subset(self, faces) -> "Mesh":
        """The mesh of some triangles (a boolean mask or indices), with only the vertices they use."""
        F = self.F[faces]
        used = np.zeros(len(self.V), bool)
        used[F.ravel()] = True
        remap = np.cumsum(used) - 1
        m = Mesh(self.V[used], remap[F], self.N[used], self.grid, self.level, self.sign)
        return m

    def transformed(self, R=None, t=(0.0, 0.0, 0.0), scale: float = 1.0) -> "Mesh":
        r"""The mesh turned by the $3 \times 3$ matrix ``R``, scaled and moved by ``t`` (normals turned with it)."""
        R = np.eye(3) if R is None else np.asarray(R, float)
        return Mesh(self.V @ R.T * scale + np.asarray(t, float), self.F, self.N @ R.T)


# ---------------------------------------------------------------- the field on a grid
class Grid:
    r"""A scalar field sampled on a regular grid, which can be interpolated and cut into isosurfaces.

    ``values`` has shape (nx, ny, nz), and the sample $(i, j, k)$ sits at $o + h\,(i, j, k)$, with $o$ the ``origin`` and $h$ the
    ``spacing``. Callable: ``g(P)`` interpolates at points ``P`` (n, 3) (trilinear; outside the grid, the
    nearest edge's values)."""

    def __init__(self, values, origin=(0.0, 0.0, 0.0), spacing=1.0):
        self.values = np.asarray(values, float)
        if self.values.ndim != 3 or min(self.values.shape) < 2:
            raise ValueError("a Grid needs values of shape (nx, ny, nz), each at least 2")
        self.origin = np.asarray(origin, float).reshape(3)
        self.spacing = np.broadcast_to(np.asarray(spacing, float), (3,)).copy()
        self._grad = None

    def __repr__(self):
        return f"Grid({'×'.join(map(str, self.values.shape))}, spacing {self.spacing.round(4).tolist()})"

    @property
    def shape(self):
        return self.values.shape

    @classmethod
    def of(cls, f, lo, hi, spacing: float = 0.2) -> "Grid":
        """``f(X, Y, Z)`` (numpy arrays in, one array out) sampled on the box from ``lo`` to ``hi``."""
        lo, hi = np.asarray(lo, float), np.asarray(hi, float)
        n = np.maximum(np.ceil((hi - lo) / spacing).astype(int) + 1, 2)
        h = (hi - lo) / (n - 1)
        axes = [lo[i] + h[i] * np.arange(n[i]) for i in range(3)]
        X, Y, Z = np.meshgrid(*axes, indexing="ij")
        return cls(f(X, Y, Z), lo, h)

    @classmethod
    def around(cls, points, f=None, pad: float = 3.0, spacing: float = 0.25, max_points: int = 4_000_000) -> "Grid":
        """A grid on the box around ``points`` (n, 3) widened by ``pad``, ``spacing`` apart (coarser when it would
        have more than ``max_points`` samples); with ``f``: f(X, Y, Z) sampled on it, else zeros."""
        P = np.asarray(points, float).reshape(-1, 3)
        lo, hi = P.min(0) - pad, P.max(0) + pad
        n = np.prod((hi - lo) / spacing + 1)
        if n > max_points:
            spacing *= (n / max_points) ** (1 / 3)
        if f is None:
            g = cls.of(lambda X, Y, Z: np.zeros_like(X), lo, hi, spacing)
            return g
        return cls.of(f, lo, hi, spacing)

    def axes(self):
        """The sample coordinates along x, y and z."""
        return [self.origin[i] + self.spacing[i] * np.arange(self.shape[i]) for i in range(3)]

    def points(self):
        """X, Y, Z: every sample's coordinates (arrays shaped as ``values``)."""
        return np.meshgrid(*self.axes(), indexing="ij")

    def _interp(self, A, P):
        P = np.asarray(P, float).reshape(-1, 3)
        q = (P - self.origin) / self.spacing
        n = np.array(A.shape[:3])
        i0 = np.clip(np.floor(q).astype(int), 0, n - 2)
        f = np.clip(q - i0, 0.0, 1.0)
        # the eight corners gathered from the flat array (one index each instead of three)
        flat = A.reshape((-1,) + A.shape[3:])
        sy, sx = n[2], n[1] * n[2]
        base = i0[:, 0] * sx + i0[:, 1] * sy + i0[:, 2]
        out = 0.0
        for dx in (0, 1):
            wx = f[:, 0] if dx else 1 - f[:, 0]
            for dy in (0, 1):
                wy = f[:, 1] if dy else 1 - f[:, 1]
                for dz in (0, 1):
                    wz = f[:, 2] if dz else 1 - f[:, 2]
                    w = wx * wy * wz
                    v = flat[base + (dx * sx + dy * sy + dz)]
                    out = out + (w[:, None] * v if v.ndim == 2 else w * v)
        return out

    def __call__(self, P) -> np.ndarray:
        return self._interp(self.values, P)

    def gradient(self, P) -> np.ndarray:
        """(n, 3) the field's gradient at P (central differences, interpolated)."""
        if self._grad is None:
            self._grad = np.stack(np.gradient(self.values, *self.spacing), -1)
        return self._interp(self._grad, P)

    def project(self, P, level: float, steps: int = 2) -> np.ndarray:
        """Points P moved along the gradient onto the level (Newton steps, each at most a grid spacing)."""
        P = np.asarray(P, float).copy()
        h = float(self.spacing.min())
        top = self.origin + self.spacing * (np.array(self.shape) - 1)
        inner = ((P >= self.origin - 1e-9) & (P <= top + 1e-9)).all(1)  # a cap closing the grid's edge stays put
        for _ in range(steps):
            g = self.gradient(P)
            gg = np.einsum("ij,ij->i", g, g)
            step = np.where((gg > 1e-20) & inner, (self(P) - level) / np.maximum(gg, 1e-20), 0.0)[:, None] * g
            n = np.linalg.norm(step, axis=1, keepdims=True)
            P -= step * np.minimum(1.0, h / np.maximum(n, 1e-30))
        return P

    def isosurface(self, level: float, inside: str = "above", smooth: int = 4, closed: bool = True) -> Mesh:
        """The surface where the field equals ``level`` (see :func:`isosurface`)."""
        return isosurface(self, level, inside=inside, smooth=smooth, closed=closed)

    def __neg__(self) -> "Grid":
        return Grid(-self.values, self.origin, self.spacing)


# ---------------------------------------------------------------- marching tetrahedra
def isosurface(field, level: float, origin=(0.0, 0.0, 0.0), spacing=1.0, inside: str = "above", smooth: int = 4,
               closed: bool = True) -> Mesh:
    r"""Cut the surface where a sampled field equals a given level, returning it as a closed, outward-facing mesh.

    The level set $\{\, p : f(p) = c \,\}$ of the field $f$ at the value $c$ = ``level`` comes back as a :class:`Mesh`; ``field`` is a :class:`Grid` or an array
    (nx, ny, nz) with ``origin`` and ``spacing``. ``inside``: "above" (the field is larger inside, as a density) or "below" (as a
    distance); the triangles face outward. ``smooth``: Taubin iterations, then back onto the level (0: the raw
    marching-tetrahedra mesh); ``closed``: pad the grid so surfaces cut by its edge close there."""
    g = field if isinstance(field, Grid) else Grid(field, origin, spacing)
    if inside not in ("above", "below"):
        raise ValueError('inside must be "above" or "below"')
    sign = 1.0 if inside == "above" else -1.0
    A = g.values * sign
    lev = float(level) * sign
    o = g.origin
    if closed:
        A = np.pad(A, 1, constant_values=min(float(np.nanmin(A)), lev) - 1.0)
        o = o - g.spacing
    A = np.nan_to_num(A, nan=lev - 1.0)
    V, F = _march(A, lev, o, g.spacing)
    m = Mesh(V, F, None, g, level, sign)
    if smooth and len(F):
        m = m.smooth(int(smooth))
    return m


def _march(A, level, origin, h):
    nx, ny, nz = A.shape
    ins = A > level
    c = [ins[dx:nx - 1 + dx, dy:ny - 1 + dy, dz:nz - 1 + dz] for dx, dy, dz in _CORNERS]
    anyin = np.logical_or.reduce(c)
    allin = np.logical_and.reduce(c)
    cubes = np.argwhere(anyin & ~allin)
    if not len(cubes):
        return np.zeros((0, 3)), np.zeros((0, 3), np.int64)
    idx = cubes[:, None, :] + _CORNERS[None]  # (k, 8, 3)
    lin = (idx[..., 0] * ny + idx[..., 1]) * nz + idx[..., 2]
    T = lin[:, _TETS].reshape(-1, 4)  # (k·6, 4) global sample indices
    flat = A.ravel()
    vals = flat[T]
    code = (vals > level) @ np.array([1, 2, 4, 8])
    live = (code > 0) & (code < 15)
    T, vals, code = T[live], vals[live], code[live]
    ok = _CASE_OK[code]  # (t, 2)
    tri = _CASE_TRI[code]  # (t, 2, 3, 2)
    which = np.nonzero(ok)
    tet, slot = which
    e = tri[tet, slot]  # (m, 3, 2) corners
    ga = T[tet[:, None], e[..., 0]]
    gb = T[tet[:, None], e[..., 1]]
    lo, hi = np.minimum(ga, gb), np.maximum(ga, gb)
    key = lo * (nx * ny * nz) + hi
    ukey, inv = np.unique(key.ravel(), return_inverse=True)
    F = inv.reshape(-1, 3).astype(np.int64)
    a, b = ukey // (nx * ny * nz), ukey % (nx * ny * nz)
    fa, fb = flat[a], flat[b]
    t = np.clip((level - fa) / np.where(fb != fa, fb - fa, 1.0), 0.0, 1.0)

    def pos(i):
        k = i % nz
        j = (i // nz) % ny
        ii = i // (ny * nz)
        return origin + np.stack([ii, j, k], 1) * h

    pa, pb = pos(a), pos(b)
    V = pa + (pb - pa) * t[:, None]
    # orientation: each triangle's normal points from the tetrahedron's inside corners to its outside ones
    P = pos(T.ravel()).reshape(-1, 4, 3)[tet]
    inside = (vals[tet] > level)[..., None]
    nin = np.maximum(inside.sum(1), 1)
    nout = np.maximum((~inside).sum(1), 1)
    out = (P * ~inside).sum(1) / nout - (P * inside).sum(1) / nin
    # (judged on the edges' midpoints: never degenerate, so a triangle squeezed to nothing is still oriented)
    M = (P[np.arange(len(tet))[:, None], e[..., 0]] + P[np.arange(len(tet))[:, None], e[..., 1]]) / 2
    X = np.cross(M[:, 1] - M[:, 0], M[:, 2] - M[:, 0])
    flip = np.einsum("ij,ij->i", X, out) < 0
    F[flip] = F[flip][:, [0, 2, 1]]
    return V, F


# ---------------------------------------------------------------- flat drawing: regions of a mesh as outlines
def clip(F, A, col: int, t: float, B=None):
    """The part of the triangles F where the vertex attribute ``A[:, col]`` is at least ``t`` (linear across each triangle):
    (A2, F2), every attribute of the new vertices interpolated, new vertices shared between neighbouring triangles
    and every triangle keeping its orientation. With ``B``, the boundary of F as directed edges (k, 2) (empty for a
    closed mesh), returns (A2, F2, B2) with the boundary of the part: the cut, plus what stays of B — so regions
    clipped one inside another never search for their edges."""
    F = np.asarray(F, np.int64).reshape(-1, 3)
    n = len(A)
    nb = None if B is None else np.asarray(B, np.int64).reshape(-1, 2)
    empty = np.zeros((0, 2), np.int64)
    if not len(F):
        return (A, F) if B is None else (A, F, empty)
    s = A[:, col] - t
    up = s >= 0
    u = up[F]
    cnt = u.sum(1)
    keep = F[cnt == 3]
    one, two = F[cnt == 1], F[cnt == 2]
    if len(one):  # the vertex above first: (a, b, c) → (a, ab, ac)
        r = np.argmax(u[cnt == 1], 1)
        one = np.take_along_axis(one, (r[:, None] + np.arange(3)) % 3, 1)
    if len(two):  # the vertex below last: (a, b, c) → (a, b, bc) + (a, bc, ca)
        r = (np.argmin(u[cnt == 2], 1) + 1) % 3
        two = np.take_along_axis(two, (r[:, None] + np.arange(3)) % 3, 1)
    E = np.concatenate([one[:, [0, 1]], one[:, [0, 2]], two[:, [1, 2]], two[:, [2, 0]]])
    if not len(E):
        if B is None:
            return A, keep
        return A, keep, (nb[up[nb[:, 0]] & up[nb[:, 1]]] if len(nb) else empty)
    nn = np.int64(n)
    lo, hi = np.minimum(E[:, 0], E[:, 1]), np.maximum(E[:, 0], E[:, 1])
    uk, inv = np.unique(lo * nn + hi, return_inverse=True)
    i, j = uk // nn, uk % nn
    w = s[i] / np.where(s[i] != s[j], s[i] - s[j], 1.0)
    A2 = np.concatenate([A, A[i] + (A[j] - A[i]) * w[:, None]])
    ids = n + inv.ravel()
    n1, n2 = len(one), len(two)
    ab, ac = ids[:n1], ids[n1:2 * n1]
    bc, ca = ids[2 * n1:2 * n1 + n2], ids[2 * n1 + n2:]
    F2 = np.concatenate([keep, np.stack([one[:, 0], ab, ac], 1), np.stack([two[:, 0], two[:, 1], bc], 1),
                         np.stack([two[:, 0], bc, ca], 1)])
    if B is None:
        return A2, F2
    parts = [np.stack([ab, ac], 1), np.stack([bc, ca], 1)]  # the cut, oriented as its triangles
    if len(nb):
        ua, ub = up[nb[:, 0]], up[nb[:, 1]]
        parts.append(nb[ua & ub])
        for m, first in ((ua & ~ub, True), (~ua & ub, False)):  # an edge crossing the level: its kept half
            if m.any():
                e = nb[m]
                key = np.minimum(e[:, 0], e[:, 1]) * nn + np.maximum(e[:, 0], e[:, 1])
                mid = n + np.searchsorted(uk, key)
                parts.append(np.stack([e[:, 0], mid], 1) if first else np.stack([mid, e[:, 1]], 1))
    return A2, F2, np.concatenate(parts)


def boundary(F, n: int) -> np.ndarray:
    """The directed edges (k, 2) of the triangles F that no other triangle shares the other way: the boundary."""
    F = np.asarray(F, np.int64).reshape(-1, 3)
    if not len(F):
        return np.zeros((0, 2), np.int64)
    h = F[:, [0, 1, 1, 2, 2, 0]].reshape(-1, 2)
    nn = np.int64(n)
    fwd = np.sort(h[:, 0] * nn + h[:, 1])
    rev = h[:, 1] * nn + h[:, 0]
    i = np.searchsorted(fwd, rev)  # (a sorted lookup: about 3x faster than np.isin at these sizes)
    return h[fwd[np.minimum(i, len(fwd) - 1)] != rev]


def outline(F, n: int, B=None):
    """The boundary of the triangles F (vertex count n; or the boundary edges ``B`` themselves, as :func:`clip`
    gives them) as closed loops: (order, starts) — ``order`` the vertices of every loop one after another,
    ``starts`` where each loop begins. Each loop keeps the triangles' orientation, so filled with the non-zero rule
    the loops cover exactly the triangles (each point as often as triangles cover it)."""
    b = boundary(F, n) if B is None else np.asarray(B, np.int64).reshape(-1, 2)
    m = len(b)
    if not m:
        return np.zeros(0, np.int64), np.zeros(0, np.int64)
    # pair each edge's end with an edge starting there: the k-th edge into a vertex → the k-th edge out of it
    by_end = np.argsort(b[:, 1], kind="stable")
    by_start = np.argsort(b[:, 0], kind="stable")
    nxt = np.empty(m, np.int64)
    nxt[by_end] = by_start
    idx = np.arange(m)
    lab, p = idx.copy(), nxt.copy()
    steps = int(np.ceil(np.log2(m + 1))) + 1
    for _ in range(steps):  # every edge labelled with the least edge of its loop
        lab = np.minimum(lab, lab[p])
        p = p[p]
    succ = np.where(nxt == lab, idx, nxt)  # each loop cut before its least edge
    r = (succ != idx).astype(np.int64)
    for _ in range(steps):  # list ranking: steps to the loop's end
        r = r + r[succ]
        succ = succ[succ]
    o = np.lexsort((-r, lab))
    loops = lab[o]
    starts = np.flatnonzero(np.r_[True, loops[1:] != loops[:-1]])
    return b[o, 0], starts


def outline_d(xy, order, starts, min_points: int = 3, tol: float = 0.8, min_area: float = 2.5) -> str:
    """SVG path data of loops (as :func:`outline` gives them) through points ``xy`` (n, 2), points closer than
    ``tol`` along a loop merged, loops enclosing less than ``min_area`` (specks of a shading band) left out."""
    if not len(order):
        return ""
    P = np.asarray(xy, float)[order]
    ends = np.r_[starts[1:], len(order)]
    if min_area > 0:
        nxt = np.arange(len(P)) + 1
        nxt[ends - 1] = starts
        cr = P[:, 0] * P[nxt, 1] - P[nxt, 0] * P[:, 1]
        area = 0.5 * np.abs(np.add.reduceat(cr, starts))
        big = area >= min_area
        if not big.all():
            if not big.any():
                return ""
            keep = np.repeat(big, ends - starts)
            P = P[keep]
            lens = (ends - starts)[big]
            starts = np.r_[0, np.cumsum(lens)[:-1]]
            ends = starts + lens
    if tol > 0:  # keep a point each time the length along its loop passes another tol
        seg = np.r_[0.0, np.hypot(*np.diff(P, axis=0).T)]
        seg[starts] = 0.0
        cum = np.cumsum(seg)
        cum -= np.repeat(cum[starts], ends - starts)
        step = np.floor(cum / tol)
        keep = np.r_[True, step[1:] != step[:-1]]
        keep[starts] = True
        loop = np.repeat(np.arange(len(starts)), ends - starts)[keep]
        P = P[keep]
        starts = np.flatnonzero(np.r_[True, loop[1:] != loop[:-1]])
        ends = np.r_[starts[1:], len(P)]
    lens = ends - starts
    big = lens >= min_points
    if not big.any():
        return ""
    if not big.all():
        P = P[np.repeat(big, lens)]
        lens = lens[big]
    # one %-format for every loop (the text of a format per point): "M x,y L x,y … Z" per loop
    tpl = "".join(["M" + "%g,%gL" * (n - 1) + "%g,%gZ" for n in lens.tolist()])
    return tpl % tuple(np.round(P, 2).ravel().tolist())
