"""The probability simplex, drawn: barycentric coordinates, the ternary plot Δ², triangle meshes with density bands,
and the Dirichlet distribution.

    T = sp.Ternary(240, 135, 200, labels=("$e_1$", "$e_2$", "$e_3$"))   # centre and side length in pt
    sx.add(T)                                   # outline and grid (``grid=n`` lines per family)
    T.pt(p)                                     # barycentric (…, 3) → pt (…, 2);  T.bary(xy) back
    T.bands(f, levels=8)                        # f(p) on a refined mesh → vector iso-bands inside the triangle
    T.points(p) T.curve(ps)
    d = sp.Dirichlet([0.5, 0.5, 0.5]);  d.pdf(p) d.logpdf(p) d.sample(n, seed) d.mean d.var
    V, F = sp.simplex_mesh(n)                   # the barycentric lattice i + j + k = n and its triangles

Convention: vertex k of the drawn triangle is the point mass e_k; the first two sit at the bottom (left, right), the
third on top. p ∈ Δ² is drawn at Σ p_k v_k.
"""
from __future__ import annotations

import math

import numpy as np

from ... import draw as _draw
from ..theme import T as _T

__all__ = ["Ternary", "Dirichlet", "simplex_mesh", "simplex_lattice", "barycentric"]


def simplex_lattice(n: int) -> np.ndarray:
    """All points (i, j, k)/n with i + j + k = n, as barycentric rows (row order: k slowest, then j)."""
    pts = [(n - j - k, j, k) for k in range(n + 1) for j in range(n + 1 - k)]
    return np.array(pts, float) / n


_MESH: dict = {}


def simplex_mesh(n: int):
    """(V, F): the lattice points of Δ² with denominator n (barycentric, (N, 3)) and its n² triangles (indices, one
    orientation)."""
    if n in _MESH:
        return _MESH[n]
    V = simplex_lattice(n)
    idx = {}
    for r, (a, b, c) in enumerate(np.round(V * n).astype(int).tolist()):
        idx[(b, c)] = r
    F = []
    for k in range(n):
        for j in range(n - k):
            F.append((idx[(j, k)], idx[(j + 1, k)], idx[(j, k + 1)]))
            if j + k + 2 <= n:
                F.append((idx[(j + 1, k)], idx[(j + 1, k + 1)], idx[(j, k + 1)]))
    _MESH[n] = (V, np.array(F, np.int64))
    return _MESH[n]


def barycentric(xy, verts) -> np.ndarray:
    """Barycentric coordinates of points ``xy`` (…, 2) for the triangle ``verts`` (3, 2)."""
    V = np.asarray(verts, float)
    A = np.vstack([V.T, np.ones(3)])
    xy = np.asarray(xy, float)
    rhs = np.concatenate([xy.reshape(-1, 2).T, np.ones((1, xy.reshape(-1, 2).shape[0]))])
    return np.linalg.solve(A, rhs).T.reshape(xy.shape[:-1] + (3,))


class Ternary:
    """The simplex Δ² as an equilateral triangle centred at (cx, cy) with side ``side`` (pt). Drawn (call it, or
    ``sx.add``) as its outline and ``grid`` lines per family (p_k = i/grid); ``labels``: three LaTeX labels at the
    vertices. ``T.pt`` / ``T.bary`` convert, ``T.bands`` / ``T.points`` / ``T.curve`` draw on it."""

    def __init__(self, cx: float, cy: float, side: float, labels=None, grid: int = 4, size: float = 10.0,
                 color=None, grid_color=None):
        h = side * math.sqrt(3) / 2
        self.cx, self.cy, self.side = cx, cy, side
        # centroid at (cx, cy): bottom edge h/3 below it, the apex 2h/3 above (y down)
        self.V = np.array([[cx - side / 2, cy + h / 3], [cx + side / 2, cy + h / 3], [cx, cy - 2 * h / 3]])
        self.labels, self.grid, self.size = labels, grid, size
        self.color, self.grid_color = color, grid_color
        self.__name__ = "Ternary"

    def pt(self, p) -> np.ndarray:
        """Barycentric (…, 3) → pt (…, 2)."""
        return np.asarray(p, float) @ self.V

    def bary(self, xy) -> np.ndarray:
        return barycentric(xy, self.V)

    def grid_lines(self, n: int | None = None) -> list:
        """The lines p_k = i/n (i = 1 … n − 1) of the three families, as pt segments."""
        n = self.grid if n is None else n
        segs = []
        for k in range(3):
            a, b = (k + 1) % 3, (k + 2) % 3
            for i in range(1, n):
                c = i / n
                p, q = np.zeros(3), np.zeros(3)
                p[k] = q[k] = c
                p[a], q[b] = 1 - c, 1 - c
                segs.append(self.pt(np.array([p, q])))
        return segs

    def __call__(self):
        t = _T()
        if self.grid and self.grid > 1:
            _draw.multi(self.grid_lines(), stroke=self.grid_color or t.grid, width=0.6, fill=None)
        _draw.poly(self.V, closed=True, stroke=self.color or t.soft, width=1.0, fill=None)
        if self.labels:
            off = np.array([[-6, 12], [6, 12], [0, -7]])
            anchors = ("right", "left", "center")
            for k in range(3):
                x, y = self.V[k] + off[k]
                _draw.tex(self.labels[k], float(x), float(y), self.size, t.ink, anchors[k])

    def mesh(self, n: int = 48):
        """(V barycentric, F triangles, xy pt) of the refined triangle."""
        V, F = simplex_mesh(n)
        return V, F, self.pt(V)

    def bands(self, f, levels: int = 8, n: int = 48, vmax=None, gamma: float = 1.6, lo: float = 0.14, colors=None,
              opacity=None, clamp: float = 1e-4):
        """The density ``f(p)`` (p: (N, 3) barycentric rows, kept ``clamp`` inside the boundary, where Dirichlet
        densities with α < 1 blow up) as ``levels`` filled iso-bands on an n-refined mesh (one path per level,
        nested, seam-free). ``vmax``: full colour (default the 97th percentile, so a corner singularity doesn't
        wash the rest out, and at least 1.6 × the mean, so a flat density sits mid-ramp). Returns the values."""
        from ...plot.fields import mesh_band_paths
        from ..theme import density_colors
        from .bands import density_levels
        V, F, xy = self.mesh(n)
        Vc = np.clip(V, clamp, None)
        Vc /= Vc.sum(1, keepdims=True)
        vals = np.asarray(f(Vc), float)
        fin = vals[np.isfinite(vals)]
        top = (max(float(np.percentile(fin, 97)), 1.6 * float(fin.mean())) if len(fin) else 0.0) if vmax is None \
            else float(vmax)
        if not top > 0:
            return vals
        levs = density_levels(top, levels, gamma)
        cols = colors or density_colors(lo + (1 - lo) * np.arange(levels) / max(levels - 1, 1))
        s = _draw.session()
        for k, d in enumerate(mesh_band_paths(xy, F, vals, levs)):
            if d:
                ap = {"fill": cols[k], "stroke": None}
                if opacity is not None:
                    ap["opacity"] = opacity
                s.queue("path.create", d=d, closed=True, appearance=ap)
        return vals

    def points(self, p, r: float = 1.4, color=None, opacity=None):
        """Particles at barycentric points ``p`` (n, 3)."""
        from .bands import particles
        particles(None, self.pt(p), r=r, color=color, opacity=opacity, clip=False)

    def curve(self, ps, color=None, width: float = 1.6, dash=None, opacity=None):
        """A polyline through barycentric points ``ps`` (n, 3)."""
        look = {"stroke": color or _T().sky, "width": width, "fill": None}
        if dash is not None:
            look["dash"] = dash
        if opacity is not None:
            look["opacity"] = opacity
        _draw.poly(self.pt(ps), **look)


class Dirichlet:
    """The Dirichlet distribution Dir(α) on Δ^{K−1}: density Γ(Σα) / Π Γ(α_k) · Π p_k^{α_k − 1}."""

    def __init__(self, alpha):
        self.alpha = np.asarray(alpha, float).ravel()
        if (self.alpha <= 0).any():
            raise ValueError("Dirichlet: every α_k > 0")
        a = self.alpha
        self._lognorm = math.lgamma(a.sum()) - sum(math.lgamma(x) for x in a)

    def __repr__(self):
        return f"Dirichlet({np.round(self.alpha, 4).tolist()})"

    @property
    def K(self) -> int:
        return len(self.alpha)

    @property
    def mean(self) -> np.ndarray:
        return self.alpha / self.alpha.sum()

    @property
    def var(self) -> np.ndarray:
        a0 = self.alpha.sum()
        m = self.mean
        return m * (1 - m) / (a0 + 1)

    def logpdf(self, p) -> np.ndarray:
        """log density at points ``p`` (…, K) of the simplex (−inf outside, or +inf at a face where α_k < 1)."""
        p = np.asarray(p, float)
        with np.errstate(divide="ignore", invalid="ignore"):
            lp = self._lognorm + ((self.alpha - 1) * np.log(p)).sum(-1)
        inside = (p >= 0).all(-1) & (np.abs(p.sum(-1) - 1) < 1e-9)
        return np.where(inside, np.nan_to_num(lp, nan=-np.inf), -np.inf)

    def pdf(self, p) -> np.ndarray:
        return np.exp(self.logpdf(p))

    def sample(self, n: int, seed=0) -> np.ndarray:
        """``n`` draws, (n, K) (normalised Gamma(α_k) variables)."""
        from ._rng import substream
        g = seed if isinstance(seed, np.random.Generator) else substream(seed, "dirichlet")
        x = g.gamma(self.alpha, size=(int(n), self.K))
        return x / x.sum(1, keepdims=True)
