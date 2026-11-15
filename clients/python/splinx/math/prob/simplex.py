r"""The probability simplex drawn as triangles, tetrahedra and products, with the Dirichlet distribution and
Fisher–Rao geometry.

A probability vector over three outcomes is a point of the triangle $\Delta^2$, over four a point of the tetrahedron
$\Delta^3$. This module draws these simplices: barycentric coordinates, the ternary plot with straight or Fisher–Rao
grids, triangle meshes carrying density bands, the Dirichlet distribution, a turning tetrahedron and products of
simplices (the square, the prism and the duoprism). It is the stage for the categorical diffusions of :mod:`catdiff`
and the Beckmann transport of :mod:`dbtm`.

    T = sp.Ternary(240, 135, 200, labels=("$e_1$", "$e_2$", "$e_3$"))   # centre and side length in pt
    T = sp.Ternary(240, 135, 200, geometry="fisher_rao")   # the grid curved: Fisher–Rao geodesics, evenly spaced
    sp.fisher_rao(p, q) sp.fisher_rao_geodesic(p, q, t) sp.hellinger(p, q) sp.sqrt_lift(p)
    sx.add(T)                                   # outline and grid (grid=n lines per family)
    T.pt(p)                                     # barycentric (..., 3) to pt (..., 2);  T.bary(xy) back
    T.bands(f, levels=8)                        # f(p) on a refined mesh as vector iso-bands inside the triangle
    T.points(p) T.curve(ps)
    d = sp.Dirichlet([0.5, 0.5, 0.5]);  d.pdf(p) d.logpdf(p) d.sample(n, seed) d.mean d.var
    V, F = sp.simplex_mesh(n)                   # the barycentric lattice with denominator n and its triangles
    tet = sp.Tetrahedron(240, 135, 180, slice=0.0); sx.play(tet.turn(360), tet.sweep(1))
    X = sp.ProductSimplex((3, 2))               # the prism; (2, 2) the square, (3, 3) the duoprism

Convention: vertex $k$ of the drawn triangle is the point mass $e_k$; the first two sit at the bottom (left, right),
the third on top. A point $p \in \Delta^2$ is drawn at $\sum_k p_k v_k$, where $v_k$ are the triangle's vertices."""
from __future__ import annotations

import math

import numpy as np

from ... import draw as _draw
from ..theme import T as _T

__all__ = ["fisher_rao", "fisher_rao_geodesic", "hellinger", "sqrt_lift", "Ternary", "Dirichlet", "simplex_mesh", "simplex_lattice", "barycentric", "View3", "Tetrahedron",
           "ProductSimplex"]


def simplex_lattice(n: int) -> np.ndarray:
    """All lattice points $(i, j, k)/n$ with $i + j + k = n$, as barycentric rows.

    Rows are ordered with $k$ varying slowest, then $j$."""
    pts = [(n - j - k, j, k) for k in range(n + 1) for j in range(n + 1 - k)]
    return np.array(pts, float) / n


_MESH: dict = {}


def simplex_mesh(n: int):
    r"""The lattice points of $\Delta^2$ with denominator ``n`` and the $n^2$ triangles between them, as ``(V, F)``.

    ``V`` holds barycentric rows (N, 3) and ``F`` triangle indices, all with one orientation."""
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


# ---------------------------------------------------------------- Fisher–Rao and Hellinger
def sqrt_lift(p) -> np.ndarray:
    r"""The square-root map $p \mapsto \sqrt{p}$ from the simplex onto the positive part of the unit sphere.

    It carries the Fisher–Rao metric $\sum_k dp_k^2 / p_k$ onto 4 times the round metric (the octant lift)."""
    return np.sqrt(np.clip(np.asarray(p, float), 0, None))


def fisher_rao(p, q) -> np.ndarray:
    r"""The Fisher–Rao distance between probability vectors ``p`` and ``q``.

    $$ d(p, q) = 2 \arccos \sum_k \sqrt{p_k q_k}, $$

    the distance of the metric $\sum_k dp_k^2 / p_k$. It is twice the great-circle angle between $\sqrt{p}$ and
    $\sqrt{q}$, so at most $\pi$."""
    bc = (sqrt_lift(p) * sqrt_lift(q)).sum(-1)
    return 2 * np.arccos(np.clip(bc, -1.0, 1.0))


def hellinger(p, q) -> np.ndarray:
    r"""The Hellinger distance between probability vectors ``p`` and ``q``, a number in $[0, 1]$.

    $$ H(p, q) = \Big( \tfrac{1}{2} \sum_k \big( \sqrt{p_k} - \sqrt{q_k} \big)^2 \Big)^{1/2}, $$

    the chord between $\sqrt{p}$ and $\sqrt{q}$ divided by $\sqrt{2}$."""
    return np.sqrt(0.5 * ((sqrt_lift(p) - sqrt_lift(q)) ** 2).sum(-1))


def fisher_rao_geodesic(p, q, t) -> np.ndarray:
    r"""Points on the Fisher–Rao geodesic from ``p`` to ``q`` at times ``t`` (a scalar or an array).

    The geodesic is the great-circle arc (slerp) between $\sqrt{p}$ and $\sqrt{q}$, squared back onto the simplex.
    It has constant speed: $d(p, \gamma(t)) = t \, d(p, q)$."""
    a, b = sqrt_lift(p), sqrt_lift(q)
    th = np.arccos(np.clip((a * b).sum(), -1.0, 1.0))
    t = np.asarray(t, float)
    if th < 1e-12:
        g = a + (b - a) * t[..., None]
    else:
        g = (np.sin((1 - t) * th)[..., None] * a + np.sin(t * th)[..., None] * b) / np.sin(th)
    g = g ** 2
    return g / g.sum(-1, keepdims=True)


def barycentric(xy, verts) -> np.ndarray:
    """Barycentric coordinates of points ``xy`` (..., 2) for the triangle ``verts`` (3, 2)."""
    V = np.asarray(verts, float)
    A = np.vstack([V.T, np.ones(3)])
    xy = np.asarray(xy, float)
    rhs = np.concatenate([xy.reshape(-1, 2).T, np.ones((1, xy.reshape(-1, 2).shape[0]))])
    return np.linalg.solve(A, rhs).T.reshape(xy.shape[:-1] + (3,))


class Ternary:
    r"""The simplex $\Delta^2$ drawn as an equilateral triangle, with a grid, labels and tools to draw on it.

    The triangle is centred at (cx, cy) with side ``side`` (pt). Calling it, or ``sx.add``, draws its outline and
    ``grid`` lines per family (the lines $p_k = i / \mathrm{grid}$); ``labels`` are three LaTeX labels at the
    vertices. ``geometry="fisher_rao"`` curves the grid into Fisher–Rao geodesics. ``T.pt`` and ``T.bary`` convert
    coordinates; ``T.bands``, ``T.points`` and ``T.curve`` draw on it."""

    def __init__(self, cx: float, cy: float, side: float, labels=None, grid: int = 4, size: float = 10.0,
                 color=None, grid_color=None, geometry: str = "euclidean"):
        h = side * math.sqrt(3) / 2
        self.cx, self.cy, self.side = cx, cy, side
        # centroid at (cx, cy): bottom edge h/3 below it, the apex 2h/3 above (y down)
        self.V = np.array([[cx - side / 2, cy + h / 3], [cx + side / 2, cy + h / 3], [cx, cy - 2 * h / 3]])
        self.labels, self.grid, self.size = labels, grid, size
        self.color, self.grid_color = color, grid_color
        if geometry not in ("euclidean", "fisher_rao"):
            raise ValueError("Ternary: geometry 'euclidean' or 'fisher_rao'")
        self.geometry = geometry
        self.__name__ = "Ternary"

    def pt(self, p) -> np.ndarray:
        """Convert barycentric points (..., 3) to page coordinates in pt (..., 2)."""
        return np.asarray(p, float) @ self.V

    def bary(self, xy) -> np.ndarray:
        """Convert page coordinates in pt (..., 2) to barycentric points (..., 3)."""
        return barycentric(xy, self.V)

    def grid_lines(self, n: int | None = None) -> list:
        r"""The grid lines $p_k = i/n$ for $i = 1, \dots, n - 1$ of the three families, as pt segments."""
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

    def fisher_rao_lines(self, n: int | None = None, m: int = 40) -> list:
        r"""The curved Fisher–Rao grid, as pt polylines of ``m`` points.

        For each vertex $e_k$, the points at Fisher–Rao distance $2\theta_i$ from it on its two edges, with
        $\theta_i = i\pi / (2n)$ (evenly spaced in that distance), are joined by Fisher–Rao geodesics."""
        n = self.grid if n is None else n
        out = []
        u = np.linspace(0, 1, m)
        for k in range(3):
            a, b = (k + 1) % 3, (k + 2) % 3
            for i in range(1, n):
                th = i * np.pi / (2 * n)
                p, q = np.zeros(3), np.zeros(3)
                p[k] = q[k] = np.cos(th) ** 2
                p[a] = q[b] = np.sin(th) ** 2
                out.append(self.pt(fisher_rao_geodesic(p, q, u)))
        return out

    def __call__(self):
        t = _T()
        if self.grid and self.grid > 1:
            lines = self.fisher_rao_lines() if self.geometry == "fisher_rao" else self.grid_lines()
            _draw.multi(lines, stroke=self.grid_color or t.grid, width=0.6, fill=None)
        _draw.poly(self.V, closed=True, stroke=self.color or t.soft, width=1.0, fill=None)
        if self.labels:
            off = np.array([[-6, 12], [6, 12], [0, -7]])
            anchors = ("right", "left", "center")
            for k in range(3):
                x, y = self.V[k] + off[k]
                _draw.tex(self.labels[k], float(x), float(y), self.size, t.ink, anchors[k])

    def mesh(self, n: int = 48):
        """The refined triangle mesh, as barycentric vertices, triangles and pt coordinates."""
        V, F = simplex_mesh(n)
        return V, F, self.pt(V)

    def bands(self, f, levels: int = 8, n: int = 48, vmax=None, gamma: float = 1.6, lo: float = 0.14, colors=None,
              opacity=None, clamp: float = 1e-4):
        r"""Draw the density ``f(p)`` as filled iso-bands on a refined mesh of the triangle; returns the values.

        ``p`` is passed as barycentric rows (N, 3), kept ``clamp`` inside the boundary, where Dirichlet densities
        with $\alpha_k < 1$ blow up. The ``levels`` bands are drawn on an ``n``-refined mesh, one path per level,
        nested and seam-free. ``vmax`` is the density at full colour; by default it is the 97th percentile, so that
        a corner singularity does not wash the rest out, and at least 1.6 times the mean, so that a flat density
        sits mid-ramp."""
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
        """Draw particles at barycentric points ``p`` (n, 3)."""
        from .bands import particles
        particles(None, self.pt(p), r=r, color=color, opacity=opacity, clip=False)

    def curve(self, ps, color=None, width: float = 1.6, dash=None, opacity=None):
        """Draw a polyline through barycentric points ``ps`` (n, 3)."""
        look = {"stroke": color or _T().sky, "width": width, "fill": None}
        if dash is not None:
            look["dash"] = dash
        if opacity is not None:
            look["opacity"] = opacity
        _draw.poly(self.pt(ps), **look)


class Dirichlet:
    r"""The Dirichlet distribution $\operatorname{Dir}(\alpha)$ on the simplex $\Delta^{K-1}$.

    Its density is

    $$ p(x) = \frac{\Gamma\big(\sum_k \alpha_k\big)}{\prod_k \Gamma(\alpha_k)} \prod_k x_k^{\alpha_k - 1}. $$"""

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
        r"""The log-density at points ``p`` (..., K) of the simplex.

        It is $-\infty$ outside the simplex, and $+\infty$ on a face where some $\alpha_k < 1$."""
        p = np.asarray(p, float)
        with np.errstate(divide="ignore", invalid="ignore"):
            lp = self._lognorm + ((self.alpha - 1) * np.log(p)).sum(-1)
        inside = (p >= 0).all(-1) & (np.abs(p.sum(-1) - 1) < 1e-9)
        return np.where(inside, np.nan_to_num(lp, nan=-np.inf), -np.inf)

    def pdf(self, p) -> np.ndarray:
        """The density at points ``p`` (..., K) of the simplex."""
        return np.exp(self.logpdf(p))

    def sample(self, n: int, seed=0) -> np.ndarray:
        r"""Draw ``n`` samples, shape (n, K), as normalised $\operatorname{Gamma}(\alpha_k)$ variables."""
        from ._rng import substream
        g = seed if isinstance(seed, np.random.Generator) else substream(seed, "dirichlet")
        x = g.gamma(self.alpha, size=(int(n), self.K))
        return x / x.sum(1, keepdims=True)


# ---------------------------------------------------------------- 3D views (orthographic, vector)
class View3:
    r"""An orthographic view of 3D points onto the page.

    The view turns ``az`` degrees about the vertical axis, tilts the vertical by ``el`` degrees towards the viewer,
    scales by ``scale`` pt per unit and centres at (cx, cy). ``proj(X)`` returns page points (..., 2) and depths
    (...), larger being farther. With ``camera=True``, ``az`` and ``el`` give the direction towards the camera
    instead, $(\cos e \cos a, \cos e \sin a, \sin e)$ for $a$ = ``az`` and $e$ = ``el``, the convention of the
    paper's figure code."""

    def __init__(self, cx: float, cy: float, scale: float, az: float = -30.0, el: float = 20.0,
                 camera: bool = False):
        self.cx, self.cy, self.scale, self.az, self.el, self.camera = cx, cy, scale, az, el, camera

    def proj(self, X, az=None, el=None):
        """Project 3D points ``X`` (..., 3) to page points (..., 2) and depths (...), larger being farther."""
        X = np.asarray(X, float)
        a, e = np.radians(self.az if az is None else az), np.radians(self.el if el is None else el)
        if self.camera:
            Dv = np.array([np.cos(e) * np.cos(a), np.cos(e) * np.sin(a), np.sin(e)])
            R = np.cross([0.0, 0.0, 1.0], Dv)
            R /= np.linalg.norm(R)
            U = np.cross(Dv, R)
            return np.stack([self.cx + self.scale * (X @ R), self.cy - self.scale * (X @ U)], -1), -(X @ Dv)
        x = np.cos(a) * X[..., 0] - np.sin(a) * X[..., 1]
        y = np.sin(a) * X[..., 0] + np.cos(a) * X[..., 1]
        z = X[..., 2]
        up = z * np.cos(e) - y * np.sin(e)
        depth = y * np.cos(e) + z * np.sin(e)
        return np.stack([self.cx + self.scale * x, self.cy - self.scale * up], -1), depth


_TET = np.array([[-np.sqrt(2 / 3), -np.sqrt(2) / 3, -1 / 3], [np.sqrt(2 / 3), -np.sqrt(2) / 3, -1 / 3],
                 [0.0, 2 * np.sqrt(2) / 3, -1 / 3], [0.0, 0.0, 1.0]])


class Tetrahedron:
    r"""The simplex $\Delta^3$ as a regular tetrahedron, seen orthographically and turning.

    Vertex $k$ is $e_k$, with $e_4$ on top. ``az`` and ``el`` are Values in degrees (``tet.turn(360)`` spins it).
    Faces are translucent and painted back to front; back edges are dashed.

    ``slice`` (a Value in $[0, 1]$, or None) draws the triangle $\{p \in \Delta^3 : p_4 = c\}$, a copy of $\Delta^2$
    scaled by $1 - c$, sweeping from the base to the apex. ``points=`` (a function returning points and colours)
    draws barycentric points (n, 4) between the back and the front faces; alternatively call :meth:`pt` and draw
    them yourself."""

    def __init__(self, cx: float, cy: float, size: float, az: float = -30.0, el: float = 18.0, labels=None,
                 slice=None, face_opacity: float = 10, points=None, size_label: float = 10.0):
        self.view = View3(cx, cy, size / 2)
        self.az, self.el = Value_(az), Value_(el)
        self.slice = None if slice is None else Value_(slice)
        self.labels, self.face_opacity, self.points_fn, self.size_label = labels, face_opacity, points, size_label
        self.__name__ = "Tetrahedron"

    def turn(self, by: float = 360.0, ease=None):
        """Animate the azimuth by ``by`` degrees."""
        return self.az.by(float(by), ease)

    def sweep(self, to: float = 1.0, ease=None):
        """Animate the slice level to ``to``."""
        if self.slice is None:
            raise ValueError("Tetrahedron: made without slice=")
        return self.slice.to(float(to), ease)

    def xyz(self, p) -> np.ndarray:
        """Convert barycentric points (..., 4) to 3D coordinates."""
        return np.asarray(p, float) @ _TET

    def pt(self, p):
        """Convert barycentric points (..., 4) to page points and depths."""
        return self.view.proj(self.xyz(p), self.az(), self.el())

    def slice_points(self, c: float) -> np.ndarray:
        r"""The corners of the slice $\{p_4 = c\}$ in barycentric coordinates, shape (3, 4)."""
        Q = np.zeros((3, 4))
        Q[np.arange(3), np.arange(3)] = 1 - c
        Q[:, 3] = c
        return Q

    def __call__(self):
        t = _T()
        V, dep = self.view.proj(_TET, self.az(), self.el())
        faces = [(0, 1, 2), (0, 1, 3), (1, 2, 3), (0, 2, 3)]
        # a face is at the back if the vertex not on it is nearer the viewer than the face's centre
        other = [3, 2, 0, 1]
        back = [dep[o] < dep[list(f)].mean() for f, o in zip(faces, other)]
        edges = [(i, j) for i in range(4) for j in range(i + 1, 4)]
        # an edge is hidden when both faces through it are back faces
        hidden = [all(back[k] for k, f in enumerate(faces) if i in f and j in f) for i, j in edges]
        for k, f in enumerate(faces):
            if back[k]:
                _draw.poly(V[list(f)], closed=True, fill=t.violet, stroke=None, opacity=self.face_opacity * 0.6)
        hid = [V[[i, j]] for (i, j), h in zip(edges, hidden) if h]
        if hid:
            _draw.multi(hid, stroke=t.soft, width=0.7, fill=None, dash=[3, 3], opacity=60)
        if self.slice is not None:
            c = float(self.slice())
            S, _ = self.pt(self.slice_points(c))
            _draw.poly(S, closed=True, fill=t.lilac, stroke=t.lilac, width=1.0, opacity=28)
        if self.points_fn is not None:
            self.points_fn(self)
        for k, f in enumerate(faces):
            if not back[k]:
                _draw.poly(V[list(f)], closed=True, fill=t.sky, stroke=None, opacity=self.face_opacity)
        vis = [V[[i, j]] for (i, j), h in zip(edges, hidden) if not h]
        _draw.multi(vis, stroke=t.soft, width=1.1, fill=None)
        if self.labels:
            ctr = V.mean(0)
            for k in range(4):
                d = V[k] - ctr
                d = d / (np.linalg.norm(d) or 1)
                x, y = V[k] + d * (self.size_label * 1.1) + [0, self.size_label * 0.35]
                _draw.tex(self.labels[k], float(x), float(y), self.size_label, t.ink, "center")


def Value_(v):
    from ...anim.timeline import Value
    return Value(float(v))


# ---------------------------------------------------------------- products of simplices
_TRI = np.array([[0.0, 1.0], [-0.866, -0.5], [0.866, -0.5]])  # the triangle of the paper's figures


class ProductSimplex:
    r"""A product of two simplices (square, prism or duoprism), drawn in 3D and turning.

    The product is $\Delta^{v_1 - 1} \times \Delta^{v_2 - 1}$ with ``sizes`` $(v_1, v_2)$, after the figures of
    Herter, "Discrete Beckmann Transport on Products of Simplices".

    - $(2, 2)$: the square.
    - $(3, 2)$: the prism $\Delta^2 \times \Delta^1$, the triangle in the plane and the second factor as height
      (``height`` high).
    - $(3, 3)$: the 3-3 duoprism $\Delta^2 \times \Delta^2$, through the linear map
      $(p, q) \mapsto (p^\top \Theta, 0) + \beta \, (q^\top \Theta) [u_1 \; u_2]^\top$, with $\Theta$ the triangle,
      $\beta$ = ``beta`` and $u_1, u_2$ tilted directions turned by ``phi``. In it every vertex of the first factor
      carries a small copy of the second (the word triangle of a cluster).

    A point $x = (p \mid q)$ has $v_1 + v_2$ coordinates. ``az`` and ``el`` (Values; degrees, the camera direction
    as in the figure code, default $-100^\circ$ and $58^\circ$) turn the 3D view, and ``pt(x)`` gives page points.
    Drawn are the 1-skeleton (the product of the two complete graphs: vertices $(i, j)$, with an edge where one
    index changes), faint faces for the prism, and the vertices."""

    def __init__(self, sizes=(3, 2), cx: float = 240, cy: float = 135, scale: float = 80, az: float = -100.0,
                 el: float = 58.0, phi: float = 0.4, beta: float = 0.55, height: float = 1.25):
        self.sizes = tuple(int(s) for s in sizes)
        if self.sizes not in ((2, 2), (3, 2), (3, 3)):
            raise ValueError("ProductSimplex: sizes (2, 2), (3, 2) or (3, 3)")
        self.view = View3(cx, cy, scale, camera=True)
        self.az, self.el = Value_(az), Value_(el)
        self.phi, self.beta, self.height = phi, beta, height
        v1, v2 = self.sizes
        self.vertices = np.array([np.r_[np.eye(v1)[i], np.eye(v2)[j]] for i in range(v1) for j in range(v2)])
        self.edges = [(a, b) for a in range(len(self.vertices)) for b in range(a + 1, len(self.vertices))
                      if (self.vertices[a] != self.vertices[b]).sum() == 2]
        self.__name__ = "ProductSimplex"

    def turn(self, by: float = 360.0, ease=None):
        """Animate the azimuth by ``by`` degrees."""
        return self.az.by(float(by), ease)

    def xyz(self, x) -> np.ndarray:
        """Convert ambient points (..., $v_1 + v_2$) to 3D, in the layouts of the paper."""
        x = np.asarray(x, float)
        v1, v2 = self.sizes
        p, q = x[..., :v1], x[..., v1:]
        if self.sizes == (2, 2):
            return np.stack([2 * p[..., 1] - 1, 2 * q[..., 1] - 1, np.zeros(p.shape[:-1])], -1)
        if self.sizes == (3, 2):
            P = p @ _TRI
            return np.concatenate([P, ((q[..., 1] - 0.5) * self.height)[..., None]], -1)
        c, s = np.cos(self.phi), np.sin(self.phi)
        u1 = np.array([0.7 * c, 0.7 * s, 0.45])
        u2 = np.array([-0.7 * s, 0.7 * c, 0.45 * 0.35])
        P, Q = p @ _TRI, q @ _TRI
        return np.concatenate([P, np.zeros(P.shape[:-1] + (1,))], -1) + self.beta * (
            Q[..., 0:1] * u1 + Q[..., 1:2] * u2)

    def pt(self, x):
        """Convert ambient points (..., $v_1 + v_2$) to page points and depths."""
        return self.view.proj(self.xyz(x), self.az(), self.el())

    def cluster_triangle(self, a: int, q=None) -> np.ndarray:
        r"""Ambient points of the face of cluster ``a``, by default its corners.

        The face is $\{e_a\} \times \Delta^2$ for the duoprism and $\{e_a\} \times \Delta^1$ for the prism."""
        v1, v2 = self.sizes
        q = np.eye(v2) if q is None else np.asarray(q, float)
        return np.c_[np.tile(np.eye(v1)[a], (len(q), 1)), q]

    def __call__(self):
        t = _T()
        V, dep = self.pt(self.vertices)
        if self.sizes == (3, 2):
            v2 = 2
            tri = [[i * v2 + j for i in range(3)] for j in range(v2)]
            sides = [[i * v2, i * v2 + 1, ((i + 1) % 3) * v2 + 1, ((i + 1) % 3) * v2] for i in range(3)]
            for f in sorted(tri + sides, key=lambda f: -dep[f].mean()):
                _draw.poly(V[f], closed=True, fill=t.violet, stroke=None, opacity=7)
        if self.sizes == (3, 3):
            for a in range(3):
                C, _ = self.pt(self.cluster_triangle(a))
                _draw.poly(C, closed=True, fill=t.violet, stroke=None, opacity=10)
        segs = [V[[a, b]] for a, b in self.edges]
        _draw.multi(segs, stroke=t.soft, width=0.9, fill=None, opacity=75)
        _draw.dots(V, 2.2, t.ink)
