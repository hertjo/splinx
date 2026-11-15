r"""Groups and symmetry, from the dihedral groups and their Cayley graphs to the Platonic solids and wallpaper
patterns.

Symmetry groups are easiest to meet through the shapes they act on, and this module provides those shapes
together with the group structure. The dihedral groups appear as the symmetries of regular polygons, with their
elements, composition, Cayley table and partial motions for animation, and as Cayley graphs. The five Platonic
solids come with their rotation axes, drawn shaded in a 3D scene, and wallpaper patterns repeat one motif under
a plane symmetry group.

    D = sm.Dihedral(4)                      # the 8 symmetries of a square: four rotations, four reflections
    D.names; D.tex_names; D.matrix(g); D.mul(g, h)   # names (Unicode / LaTeX), 2 × 2 matrices, composition
    T = D.table()                           # the Cayley table (indices); D.motion(g, u): a partial motion, u in [0, 1]
    nodes, edges = sm.cayley_graph(D, ["r", "s"])
    V, F = sm.PLATONIC["icosahedron"]       # vertices (n, 3), faces (lists of indices)
    sm.draw_polyhedron(S, V, F, R=sm.rotate_about(axis, angle))
    tiles = sm.wallpaper("p4m", motif, (6, 4))   # copies of the motif's points under the group, over a 6 × 4 cell patch

For the square, the elements are $r^0, \dots, r^3, s, sr, sr^2, sr^3$, and ``D.mul(g, h)`` is the index of
$g \circ h$.
"""
from __future__ import annotations

import itertools

import numpy as np

from .. import draw as _draw
from .theme import _hex_rgb, math_theme

__all__ = ["Dihedral", "cayley_graph", "PLATONIC", "rotation_axes", "rotate_about", "draw_polyhedron", "WALLPAPER",
           "wallpaper"]


# ---------------------------------------------------------------- dihedral groups
class Dihedral:
    r"""The dihedral group of order 2n, the symmetries of a regular n-gon, with composition and matrices.

    The group $D_n$ has order $2n$. Elements $0, \dots, n - 1$ are the rotations $r^k$ (by $360k/n$ degrees), and
    $n, \dots, 2n - 1$ the reflections $s r^k$ ($s$ the reflection in the x axis, applied after $r^k$)."""

    def __init__(self, n: int):
        if n < 2:
            raise ValueError("n: at least 2")
        self.n = int(n)
        self.order = 2 * self.n
        sup = str.maketrans("0123456789", "⁰¹²³⁴⁵⁶⁷⁸⁹")
        rot = ["e"] + [f"r{'' if k == 1 else str(k).translate(sup)}" for k in range(1, n)]
        self.names = rot + ["s" if k == 0 else f"s{rot[k]}" for k in range(n)]
        trot = ["e"] + [f"r^{{{k}}}" if k > 1 else "r" for k in range(1, n)]
        self.tex_names = trot + ["s" if k == 0 else f"s{trot[k]}" for k in range(n)]
        """the names for LaTeX (``r^{2}``; :attr:`names` uses Unicode superscripts, for plain text)"""

    def index(self, name: str) -> int:
        """The index of an element by name (``"r"``, ``"sr²"``, …)."""
        return self.names.index(name)

    def matrix(self, g: int) -> np.ndarray:
        """The 2 × 2 orthogonal matrix of element ``g``."""
        n = self.n
        k = g % n
        a = 2 * np.pi * k / n
        R = np.array([[np.cos(a), -np.sin(a)], [np.sin(a), np.cos(a)]])
        return R if g < n else np.diag([1.0, -1.0]) @ R

    def mul(self, g: int, h: int) -> int:
        r"""The index of $g \circ h$ ($h$ first, then $g$)."""
        M = self.matrix(g) @ self.matrix(h)
        for x in range(self.order):
            if np.allclose(self.matrix(x), M, atol=1e-9):
                return x
        raise AssertionError("not closed")

    def table(self) -> np.ndarray:
        r"""The Cayley table: ``T[i, j]`` is the index of $g_i \circ g_j$."""
        return np.array([[self.mul(i, j) for j in range(self.order)] for i in range(self.order)])

    def is_reflection(self, g: int) -> bool:
        return g >= self.n

    def motion(self, g: int, u: float) -> np.ndarray:
        """A 2 × 2 matrix partway (``u`` in $[0, 1]$) along a natural motion to element ``g``.

        A rotation turns by the fraction $u$ of its angle; a reflection flips across its mirror (the mirror direction
        stays, the other one shrinks through zero to its mirror image), as if the shape turned over in space."""
        u = float(np.clip(u, 0.0, 1.0))
        if g < self.n:
            k = g if g <= self.n // 2 else g - self.n  # the shorter way round
            a = 2 * np.pi * k / self.n * u
            return np.array([[np.cos(a), -np.sin(a)], [np.sin(a), np.cos(a)]])
        M = self.matrix(g)  # a reflection: find its mirror direction (eigenvalue +1)
        w, v = np.linalg.eigh(M)
        d = v[:, np.argmax(w)]
        nrm = np.array([-d[1], d[0]])
        return np.outer(d, d) + np.cos(np.pi * u) * np.outer(nrm, nrm)


def cayley_graph(group: Dihedral, generators=("r", "s"), radius: float = 1.0):
    """Lay out the Cayley graph of a dihedral group for the given generators.

    Returns ``(nodes, edges)``: nodes are (order, 2) positions (the rotations on an outer circle, the reflections on
    an inner one, so $r^k$ and $s r^k$ face each other), edges a list of (from, to, generator). The generators are
    given by name."""
    n = group.n
    nodes = np.zeros((group.order, 2))
    for g in range(group.order):
        k = g % n
        a = np.pi / 2 - 2 * np.pi * k / n
        r = radius if g < n else 0.55 * radius
        nodes[g] = r * np.cos(a), r * np.sin(a)
    edges = []
    for name in generators:
        x = group.index(name)
        for g in range(group.order):
            edges.append((g, group.mul(x, g), name))
    return nodes, edges


# ---------------------------------------------------------------- Platonic solids
def _platonic():
    phi = (1 + 5 ** 0.5) / 2
    tet = np.array([[1, 1, 1], [1, -1, -1], [-1, 1, -1], [-1, -1, 1]], float)
    cube = np.array(list(itertools.product([-1, 1], repeat=3)), float)
    octa = np.array([[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]], float)
    ico = np.array([[0, s1, s2 * phi] for s1 in (-1, 1) for s2 in (-1, 1)]
                   + [[s1, s2 * phi, 0] for s1 in (-1, 1) for s2 in (-1, 1)]
                   + [[s2 * phi, 0, s1] for s1 in (-1, 1) for s2 in (-1, 1)], float)
    dodeca = np.array(list(itertools.product([-1, 1], repeat=3))
                      + [[0, s1 / phi, s2 * phi] for s1 in (-1, 1) for s2 in (-1, 1)]
                      + [[s1 / phi, s2 * phi, 0] for s1 in (-1, 1) for s2 in (-1, 1)]
                      + [[s2 * phi, 0, s1 / phi] for s1 in (-1, 1) for s2 in (-1, 1)], float)
    out = {}
    for name, V, k in [("tetrahedron", tet, 3), ("cube", cube, 4), ("octahedron", octa, 3), ("dodecahedron", dodeca, 5),
                       ("icosahedron", ico, 3)]:
        V = V / np.linalg.norm(V[0])
        out[name] = (V, _faces(V, k))
    return out


def _faces(V, k):
    """The faces (k vertices each, counter-clockwise seen from outside) of a convex polyhedron with unit vertices:
    the vertex sets on a supporting plane."""
    d = np.linalg.norm(V[:, None] - V[None], axis=2)
    edge = np.min(d[d > 1e-9])
    faces = set()
    for combo in itertools.combinations(range(len(V)), 3):
        a, b, c = V[list(combo)]
        nrm = np.cross(b - a, c - a)
        if np.linalg.norm(nrm) < 1e-9:
            continue
        nrm /= np.linalg.norm(nrm)
        if nrm @ a < 0:
            nrm = -nrm
        h = nrm @ a
        on = np.flatnonzero(np.abs(V @ nrm - h) < 1e-6)
        if (V @ nrm <= h + 1e-6).all() and len(on) == k:
            faces.add(tuple(sorted(on)))
    out = []
    for f in faces:
        P = V[list(f)]
        c = P.mean(0)
        nrm = c / np.linalg.norm(c)
        u = P[0] - c
        u /= np.linalg.norm(u)
        w = np.cross(nrm, u)
        ang = np.arctan2((P - c) @ w, (P - c) @ u)
        out.append([f[i] for i in np.argsort(ang)])
    del edge
    return out


PLATONIC = _platonic()
"""The Platonic solids by name: ``(vertices (n, 3) on the unit sphere, faces counter-clockwise from outside)``."""


def rotation_axes(name: str) -> dict:
    """Find the rotation axes of a Platonic solid, grouped by their order.

    Returns ``{k: [unit axes]}`` for its $k$-fold axes (through vertices, face centres and edge midpoints; each axis
    once)."""
    V, F = PLATONIC[name]
    cand = [V[i] for i in range(len(V))] + [V[f].mean(0) for f in F]
    for f in F:
        for a, b in zip(f, f[1:] + f[:1]):
            cand.append((V[a] + V[b]) / 2)
    axes: dict = {}
    for c in cand:
        if np.linalg.norm(c) < 1e-9:
            continue
        ax = c / np.linalg.norm(c)
        if any(abs(abs(ax @ a) - 1) < 1e-6 for lst in axes.values() for a in lst):
            continue
        for k in (5, 4, 3, 2):
            R = rotate_about(ax, 2 * np.pi / k)
            W = V @ R.T
            if all(np.min(np.linalg.norm(V - w, axis=1)) < 1e-6 for w in W):
                axes.setdefault(k, []).append(ax)
                break
    return dict(sorted(axes.items(), reverse=True))


def rotate_about(axis, angle: float) -> np.ndarray:
    """The 3 × 3 rotation matrix by an angle about an axis, by Rodrigues' formula.

    ``angle`` is in radians."""
    k = np.asarray(axis, float)
    k = k / np.linalg.norm(k)
    K = np.array([[0, -k[2], k[1]], [k[2], 0, -k[0]], [-k[1], k[0], 0]])
    return np.eye(3) + np.sin(angle) * K + (1 - np.cos(angle)) * (K @ K)


def draw_polyhedron(S, V, F, R=None, center=(0, 0, 0), size: float = 1.0, col: str | None = None,
                    edge: str | None = None, w: float = 1.2, light=(0.35, -0.45, 0.82), opacity: float = 96, glow=None):
    """Draw a shaded polyhedron in a 3D scene, faces back to front.

    The polyhedron (vertices ``V``, faces ``F``) is drawn in the 3D scene ``S``: rotated by ``R``, scaled by ``size``
    about ``center``, faces back to front (painter's order), shaded by their angle to ``light`` in ``col``, edges in
    ``edge``."""
    t = math_theme()
    V = np.asarray(V, float) @ (np.eye(3) if R is None else np.asarray(R, float)).T * size + np.asarray(center, float)
    base = _hex_rgb(col or t.violet) * 255
    L = np.asarray(light, float)
    L /= np.linalg.norm(L)
    order = []
    for f in F:
        P = V[f]
        sx_, sy_, d = S.proj(P[:, 0], P[:, 1], P[:, 2])
        nrm = np.cross(P[1] - P[0], P[2] - P[0])
        nrm /= np.linalg.norm(nrm) + 1e-12
        order.append((float(np.mean(d)), np.c_[sx_, sy_], nrm))
    for depth, pts, nrm in sorted(order, key=lambda o: o[0]):
        shade = 0.35 + 0.65 * max(0.0, float(nrm @ L))
        c = np.clip(base * shade + 0.5, 0, 255).astype(int)
        fill = "#{:02X}{:02X}{:02X}".format(*c)
        _draw.poly(pts, True, fill=fill, stroke=edge or t.lilac, width=w, opacity=opacity, glow=glow)


# ---------------------------------------------------------------- wallpaper groups
def _ops(name):
    """The point-group operations (2 × 2 matrices and offsets in cell units) and the lattice of a wallpaper group."""
    I = np.eye(2)
    R = lambda a: np.array([[np.cos(a), -np.sin(a)], [np.sin(a), np.cos(a)]])  # noqa: E731
    mx = np.diag([1.0, -1.0])   # mirror in the x axis
    my = np.diag([-1.0, 1.0])   # mirror in the y axis
    sq = np.eye(2)
    hexa = np.array([[1.0, 0.5], [0.0, np.sqrt(3) / 2]])  # columns: the lattice vectors
    table = {
        "p1": (sq, [(I, (0, 0))]),
        "p2": (sq, [(I, (0, 0)), (R(np.pi), (0, 0))]),
        "pm": (sq, [(I, (0, 0)), (my, (0, 0))]),
        "pg": (sq, [(I, (0, 0)), (my, (0, 0.5))]),
        "cm": (np.array([[1.0, 0.5], [0.0, 0.5]]), [(I, (0, 0)), (my, (0, 0))]),
        "pmm": (sq, [(I, (0, 0)), (my, (0, 0)), (mx, (0, 0)), (R(np.pi), (0, 0))]),
        "p4": (sq, [(R(k * np.pi / 2), (0, 0)) for k in range(4)]),
        "p4m": (sq, [(R(k * np.pi / 2), (0, 0)) for k in range(4)] + [(R(k * np.pi / 2) @ my, (0, 0)) for k in range(4)]),
        "p3": (hexa, [(R(2 * k * np.pi / 3), (0, 0)) for k in range(3)]),
        "p6": (hexa, [(R(k * np.pi / 3), (0, 0)) for k in range(6)]),
        "p6m": (hexa, [(R(k * np.pi / 3), (0, 0)) for k in range(6)] + [(R(k * np.pi / 3) @ my, (0, 0)) for k in range(6)]),
    }
    if name not in table:
        raise ValueError(f"wallpaper group: one of {', '.join(table)}, not {name!r}")
    return table[name]


WALLPAPER = ["p1", "p2", "pm", "pg", "cm", "pmm", "p4", "p4m", "p3", "p6", "p6m"]
"""The wallpaper groups :func:`wallpaper` builds (11 of the 17)."""


def wallpaper(group: str, motif, cells=(5, 4)) -> list[np.ndarray]:
    """Repeat a motif over a patch of the plane under a wallpaper group.

    The copies of ``motif`` (an (m, 2) polygon in cell units, around the origin) under the wallpaper ``group`` over a
    patch of ``cells`` lattice cells are returned as a list of (m, 2) arrays: the point group's images of the motif,
    then their translates. Reflections reverse a copy's orientation, so a chiral motif shows which copies are
    mirrored."""
    lattice, ops = _ops(group)
    motif = np.asarray(motif, float)
    nx, ny = cells
    out = []
    for i in range(-1, nx + 1):
        for j in range(-1, ny + 1):
            shift = lattice @ np.array([i, j], float)
            for M, off in ops:
                out.append(motif @ M.T + lattice @ np.asarray(off, float) + shift)
    return out
