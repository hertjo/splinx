r"""Pictures of Stokes' theorem, from cancelling cell circulations to boundary orientation and the planimeter.

Stokes' theorem $\int_M d\omega = \int_{\partial M} \omega$ is proved by cutting $M$ into small cells, applying the
theorem on each, and noting that the contributions of shared edges cancel. This module draws that argument: a
region cut into curvilinear cells whose circulations cancel on shared edges, boundaries traced with the
outward-normal-first orientation, columns that collapse an integral of a derivative onto the boundary of a
half-plane, and the planimeter's swept area. It complements the 2-forms of :mod:`splinx.math.manifold.forms` and
the homotopy ribbons of :mod:`splinx.math.manifold.homotopy`.

    cells = mf.CellCirculation(P, region, (0, 1), (0, 2 * np.pi), nu=6, nv=22, periodic_v=True, curl=f)
    sx.add(cells); sx.play(cells.grow(1)); sx.play(cells.cancel(1))     # loops widen to their cells' edges, then the
                                                                        # inner edges fade: only the boundary is left
    cells.circulations(alpha)                                           # (per cell, boundary): cells sum to it
    mf.oriented_boundary(P, [outer, hole], normals=True)                 # curves with arrows and outward normals
    col = mf.ColumnCollapse(P, f, x_edge=0.0); sx.play(col.sweep(1))     # each row's integral of the x-derivative
                                                                        # piles up at the edge as the edge value of f
    pl = mf.Planimeter(P, curve); sx.play(pl.trace(1)); pl.area()       # the enclosed area as signed triangles

``region(u, v)`` returns ``(x, y)`` and maps a parameter rectangle onto the region (polar coordinates for a
disc-like region, with ``periodic_v``); it should preserve orientation, so that cells are traced
counter-clockwise."""
from __future__ import annotations

import numpy as np

from ... import draw as _draw
from ...anim.timeline import Animation, Value
from ..theme import T

__all__ = ["CellCirculation", "oriented_boundary", "ColumnCollapse", "Planimeter", "line_integral"]


def line_integral(alpha, pts) -> float:
    r"""The integral of a 1-form along a polyline, by the midpoint rule on each segment.

    Returns $\int \alpha$ along ``pts`` $(n, 2)$, where ``alpha(x, y)`` returns the components $(a, b)$ of
    $\alpha = a\, dx + b\, dy$."""
    pts = np.asarray(pts, float)
    mid = 0.5 * (pts[1:] + pts[:-1])
    d = np.diff(pts, axis=0)
    a, b = alpha(mid[:, 0], mid[:, 1])
    return float(np.sum(np.asarray(a) * d[:, 0] + np.asarray(b) * d[:, 1]))


def _arrow_head(p, q, col, size, opacity=None):
    d = q - p
    L = np.hypot(*d)
    if L < 1e-9:
        return None
    d = d / L
    n = np.array([-d[1], d[0]])
    return [q, q - d * size + n * size * 0.42, q - d * size - n * size * 0.42]


class CellCirculation:
    r"""A drawing function for a region cut into cells whose circulations cancel along shared edges.

    The region ``region(u, v)`` over $[u_0, u_1] \times [v_0, v_1]$ is cut into $n_u \times n_v$ cells, the images of
    parameter rectangles, and drawn on the plot ``P``. Each cell is tinted by ``curl(x, y)`` at its centre (``pos`` or
    ``neg``, opacity by size; None leaves it untinted) and carries its own counter-clockwise loop.

    At first the loop is inset in the cell; :meth:`grow` widens it to the cell's edges, so that neighbours run along
    each shared edge in opposite directions. :meth:`cancel` fades the inner edges out and leaves the boundary, which
    thickens. ``sub`` is the number of points per cell side. Cells around a degenerate edge, such as the centre of
    polar coordinates, get no loop."""

    def __init__(self, P, region, u_range=(0.0, 1.0), v_range=(0.0, 2 * np.pi), nu: int = 6, nv: int = 22,
                 periodic_v: bool = True, curl=None, sub: int = 10, inset: float = 0.24, classes: int = 5,
                 head: float = 4.0, loop_color: str | None = None, boundary_width: float = 2.0, vmax=None):
        self.P, self.region = P, region
        self.us = np.linspace(*u_range, nu + 1)
        self.vs = np.linspace(*v_range, nv + 1)
        self.nu, self.nv, self.periodic_v, self.sub = int(nu), int(nv), periodic_v, int(sub)
        self.inset, self.classes, self.head = float(inset), int(classes), float(head)
        self.loop_color, self.boundary_width = loop_color, boundary_width
        self.g, self.c = Value(0.0), Value(0.0)
        self.show_loops = Value(1.0)
        U = 0.5 * (self.us[1:] + self.us[:-1])
        V = 0.5 * (self.vs[1:] + self.vs[:-1])
        UU, VV = np.meshgrid(U, V, indexing="ij")
        cx, cy = region(UU, VV)
        self.curl_vals = None if curl is None else np.asarray(curl(np.asarray(cx), np.asarray(cy)), float)
        if self.curl_vals is not None:
            vm = float(vmax or max(np.abs(self.curl_vals).max(), 1e-12))
            self.cls = np.clip(np.ceil(np.abs(self.curl_vals) / vm * classes), 1, classes).astype(int)
        # cell outlines, counter-clockwise in (u, v): bottom (v = v0) → right (u = u1) → top → left
        self._cells = []
        for i in range(nu):
            for j in range(nv):
                self._cells.append(self._outline(self.us[i], self.us[i + 1], self.vs[j], self.vs[j + 1]))
        # which (u, v) edges lie on the boundary of the region: u = u0 / u1 unless degenerate; v = v0 / v1 unless
        # periodic
        self._bnd = self._boundary_curves()
        v = np.linspace(self.vs[0], self.vs[-1], 50)
        p0 = self._xy(np.full_like(v, self.us[0]), v)
        self._degenerate_u0 = np.ptp(p0[:, 0]) + np.ptp(p0[:, 1]) <= 1e-9
        self.__name__ = "CellCirculation"

    def _outline(self, u0, u1, v0, v1, k=None):
        k = k or self.sub
        s = np.linspace(0, 1, k + 1)[:-1]
        uu = np.r_[u0 + (u1 - u0) * s, np.full(k, u1), u1 - (u1 - u0) * s, np.full(k, u0)]
        vv = np.r_[np.full(k, v0), v0 + (v1 - v0) * s, np.full(k, v1), v1 - (v1 - v0) * s]
        return uu, vv

    def _xy(self, uu, vv):
        x, y = self.region(np.asarray(uu, float), np.asarray(vv, float))
        return np.c_[np.asarray(x, float) * np.ones_like(uu), np.asarray(y, float) * np.ones_like(uu)]

    def _boundary_curves(self):
        out = []
        n = 200
        for u in (self.us[0], self.us[-1]):
            v = np.linspace(self.vs[0], self.vs[-1], n)
            pts = self._xy(np.full_like(v, u), v)
            if np.ptp(pts[:, 0]) + np.ptp(pts[:, 1]) > 1e-9:
                out.append(pts if u == self.us[-1] else pts[::-1])
        if not self.periodic_v:
            for v in (self.vs[0], self.vs[-1]):
                u = np.linspace(self.us[0], self.us[-1], n)
                pts = self._xy(u, np.full_like(u, v))
                if np.ptp(pts[:, 0]) + np.ptp(pts[:, 1]) > 1e-9:
                    out.append(pts if v == self.vs[0] else pts[::-1])
        return out

    def grow(self, to: float = 1.0, ease=None) -> Animation:
        return self.g.to(float(to), ease)

    def cancel(self, to: float = 1.0, ease=None) -> Animation:
        return self.c.to(float(to), ease)

    def circulations(self, alpha, k: int = 40):
        r"""The circulation of a 1-form around each cell and around the whole boundary.

        Returns the pair ($\oint \alpha$ over each cell's boundary, an array of $n_u n_v$ values; $\oint \alpha$ over the
        region's boundary). The first sums to the second, the inner edges cancelling."""
        cells = []
        for i in range(self.nu):
            for j in range(self.nv):
                uu, vv = self._outline(self.us[i], self.us[i + 1], self.vs[j], self.vs[j + 1], k)
                pts = self._xy(uu, vv)
                cells.append(line_integral(alpha, np.r_[pts, pts[:1]]))
        bnd = sum(line_integral(alpha, c) for c in self._bnd)
        return np.array(cells), float(bnd)

    def __call__(self):
        t = T()
        P = self.P
        g, c = float(self.g()), float(self.c())
        # tinted cells
        polys = [P.P(*self._xy(uu, vv).T) for uu, vv in self._cells]
        if self.curl_vals is not None:
            vals = self.curl_vals.ravel()
            cls = self.cls.ravel()
            for sign, col in ((1, t.pos), (-1, t.neg)):
                for k in range(1, self.classes + 1):
                    sel = [p for p, v, q in zip(polys, vals, cls) if q == k and (v > 0 if sign > 0 else v <= 0)]
                    if sel:
                        _draw.multi(sel, True, fill=col, stroke=None, opacity=8 + 42 * k / self.classes)
        _draw.multi(polys, True, fill=None, stroke=t.grid, width=0.4)
        # loops
        a = self.inset * (1 - g)
        lc = self.loop_color or t.ink
        loops, heads = [], []
        if float(self.show_loops()) > 0 and c < 1:
            for i in range(1 if self._degenerate_u0 else 0, self.nu):
                for j in range(self.nv):
                    u0, u1, v0, v1 = self.us[i], self.us[i + 1], self.vs[j], self.vs[j + 1]
                    du, dv = (u1 - u0) * a, (v1 - v0) * a
                    uu, vv = self._outline(u0 + du, u1 - du, v0 + dv, v1 - dv)
                    pts = P.P(*self._xy(uu, vv).T)
                    if np.ptp(pts[:, 0]) + np.ptp(pts[:, 1]) < 1.0:
                        continue
                    loops.append(np.r_[pts, pts[:1]])
                    k = self.sub
                    for e in range(4):
                        m = e * k + k // 2
                        hd = _arrow_head(pts[m - 1], pts[m + 1], lc, self.head)
                        if hd is not None:
                            heads.append(hd)
            op = 70 * float(self.show_loops()) * (1 - c)
            if loops:
                _draw.multi(loops, stroke=lc, width=0.6, fill=None, opacity=op)
            if heads:
                _draw.multi(heads, True, fill=lc, stroke=None, opacity=op)
        # the boundary, with its induced orientation
        w = self.boundary_width * (1 + 0.6 * c)
        bheads = []
        for curve in self._bnd:
            pts = P.P(curve[:, 0], curve[:, 1])
            _draw.polyline(pts, stroke=t.ink, width=w)
            for m in np.linspace(10, len(pts) - 10, 8).astype(int):
                hd = _arrow_head(pts[m - 3], pts[m + 3], t.ink, 4 + 3 * w)
                if hd is not None:
                    bheads.append(hd)
        if bheads:
            _draw.multi(bheads, True, fill=t.ink, stroke=None)


def oriented_boundary(P, curves, arrows: int = 5, normals: bool = True, color: str | None = None,
                      normal_color: str | None = None, width: float = 1.8, normal_length: float = 0.35,
                      head: float = 7.0):
    r"""Draw closed curves with arrows in their direction of travel and, optionally, their outward normals.

    The curves are lists of $(n, 2)$ points in data units, each traced in the direction given: outer boundaries
    counter-clockwise and holes clockwise, for the outward-normal-first orientation. Each gets ``arrows`` arrowheads
    and, with ``normals``, the outward normals $n$ at the same places. The normal points to the right of the direction
    of travel, so that $(n, \text{tangent})$ is positively oriented.

    Returns the pairs (point, outward normal) at the arrow points."""
    t = T()
    col, ncol = color or t.ink, normal_color or t.pos
    out = []
    heads = []
    for C in curves:
        C = np.asarray(C, float)
        pts = P.P(C[:, 0], C[:, 1])
        _draw.poly(pts, True, fill=None, stroke=col, width=width)
        idx = (np.arange(arrows) + 0.5) * len(C) / arrows
        for m in idx.astype(int):
            a, b = C[(m - 1) % len(C)], C[(m + 1) % len(C)]
            tg = (b - a) / (np.linalg.norm(b - a) + 1e-12)
            n = np.array([tg[1], -tg[0]])
            out.append((C[m], n))
            hd = _arrow_head(pts[(m - 1) % len(C)], pts[(m + 1) % len(C)], col, head)
            if hd is not None:
                heads.append(hd)
            if normals:
                q = C[m] + normal_length * n
                _draw.arrow((float(P.X(C[m][0])), float(P.Y(C[m][1]))), (float(P.X(q[0])), float(P.Y(q[1]))),
                            ncol, 1.1, 5.0)
    if heads:
        _draw.multi(heads, True, fill=col, stroke=None)
    return out


class ColumnCollapse:
    r"""A drawing function for Stokes' theorem on a half-plane, where row integrals of a derivative pile up at the edge.

    The setting is the half-plane $H^2 = \{x \le x_{\mathrm{edge}}\}$ and $\omega = f\, dy$, so that
    $d\omega = \partial_x f\, dx \wedge dy$. The function $f$, compactly supported in the plot's window, is shown as a
    heat raster.

    As ``s`` (a Value; :meth:`sweep`) runs from 0 to 1, a line sweeps each row from the left to the edge, accumulating

    $$\int_{-\infty}^{x} \partial_x f(\xi, y)\, d\xi = f(x, y)$$

    along it, and the accumulated values pile up as a profile against the edge. At $s = 1$ the profile is
    $f(x_{\mathrm{edge}}, y)$, the integrand of the boundary integral. ``rows`` is the number of rows traced."""

    def __init__(self, P, f, x_edge: float = 0.0, n: int = 160, rows: int = 14, profile_scale: float | None = None,
                 vmax: float | None = None):
        self.P, self.f, self.x_edge = P, f, float(x_edge)
        self.s = Value(0.0)
        self.xs = np.linspace(P.xa, self.x_edge, n)
        self.ys = np.linspace(P.ya, P.yb, n)
        X, Y = np.meshgrid(self.xs, self.ys)
        self.F = np.asarray(f(X, Y), float)
        self.vmax = float(vmax or max(np.abs(self.F).max(), 1e-12))
        self.rows = np.linspace(P.ya, P.yb, rows + 2)[1:-1]
        self.profile_scale = profile_scale
        self._img = None
        self.__name__ = "ColumnCollapse"

    def sweep(self, to: float = 1.0, ease=None) -> Animation:
        return self.s.to(float(to), ease)

    def _raster(self):
        if self._img is None:
            from ...anim.morphs import _rgb
            t = T()
            pos, neg, bg = (np.array(_rgb(c)) * 255 for c in (t.pos, t.neg, t.bg))
            v = np.clip(self.F / self.vmax, -1, 1)[::-1]
            a = np.abs(v)[..., None] * 0.85
            col = np.where(v[..., None] >= 0, pos, neg)
            img = np.zeros(v.shape + (4,), np.uint8)
            img[..., :3] = np.clip(bg * (1 - a) + col * a, 0, 255)
            img[..., 3] = 255
            self._img = img
        return self._img

    def edge_values(self, ys=None):
        ys = self.rows if ys is None else np.asarray(ys, float)
        return np.asarray(self.f(np.full_like(ys, self.x_edge), ys), float) * np.ones_like(ys)

    def __call__(self):
        t = T()
        P = self.P
        x0, x1 = float(P.X(P.xa)), float(P.X(self.x_edge))
        y0, y1 = float(P.Y(P.yb)), float(P.Y(P.ya))
        _draw.image(self._raster(), x0, y0, x1 - x0, y1 - y0, name="colcollapse", smooth=True)
        _draw.line(x1, y0, x1, y1, stroke=t.ink, width=1.6)
        s = float(self.s())
        if s <= 0:
            return
        xs = P.xa + s * (self.x_edge - P.xa)
        sc = self.profile_scale or 0.12 * (P.xb - P.xa) / self.vmax
        tips, lines = [], []
        for y in self.rows:
            lines.append(P.P([P.xa, xs], [y, y]))
            val = float(np.asarray(self.f(np.array([xs]), np.array([y])), float).ravel()[0])
            tips.append((y, val))
        _draw.multi(lines, stroke=t.ink, width=0.6, fill=None, opacity=55)
        # the running integrals ∫_{−∞}^{xs} ∂ₓf dx = f(xs, y), drawn as bars from the sweep line
        bars_p, bars_n = [], []
        for y, val in tips:
            px = float(P.X(xs))
            py = float(P.Y(y))
            L = val * sc / (P.xb - P.xa) * P.w
            seg = [[px, py], [px + L, py]]
            (bars_p if val >= 0 else bars_n).append(seg)
        if bars_p:
            _draw.multi(bars_p, stroke=t.pos, width=3.0, fill=None)
        if bars_n:
            _draw.multi(bars_n, stroke=t.neg, width=3.0, fill=None)


class Planimeter:
    r"""A drawing function that measures the area inside a closed curve with signed triangles, as a planimeter does.

    The area inside ``curve`` $(n, 2)$, in data units, is

    $$A = \tfrac12 \oint (x\, dy - y\, dx).$$

    As ``s`` (a Value; :meth:`trace`) goes from 0 to 1, a point runs round the curve and the triangles
    $(o, p_k, p_{k+1})$ it sweeps from the origin $o$ fill in, in ``pos`` where it turns counter-clockwise about the
    origin and in ``neg`` where it turns clockwise. ``area()`` is the signed sum so far, which ends at the enclosed
    area."""

    def __init__(self, P, curve, origin=(0.0, 0.0), opacity: float = 30, width: float = 1.6):
        self.P = P
        C = np.asarray(curve, float)
        self.C = C if np.allclose(C[0], C[-1]) else np.r_[C, C[:1]]
        self.o = np.asarray(origin, float)
        self.s = Value(0.0)
        D = self.C - self.o
        self.tri = 0.5 * (D[:-1, 0] * D[1:, 1] - D[:-1, 1] * D[1:, 0])
        self.opacity, self.width = opacity, width
        self.__name__ = "Planimeter"

    def trace(self, to: float = 1.0, ease=None) -> Animation:
        return self.s.to(float(to), ease)

    def area(self, s: float | None = None) -> float:
        s = float(self.s()) if s is None else float(s)
        k = int(round(s * len(self.tri)))
        return float(self.tri[:k].sum())

    def __call__(self):
        t = T()
        P = self.P
        k = int(round(float(self.s()) * len(self.tri)))
        o = P.P([self.o[0]], [self.o[1]])[0]
        Q = P.P(self.C[:, 0], self.C[:, 1])
        pos = [np.array([o, Q[i], Q[i + 1]]) for i in range(k) if self.tri[i] >= 0]
        neg = [np.array([o, Q[i], Q[i + 1]]) for i in range(k) if self.tri[i] < 0]
        if pos:
            _draw.multi(pos, True, fill=t.pos, stroke=None, opacity=self.opacity)
        if neg:
            _draw.multi(neg, True, fill=t.neg, stroke=None, opacity=self.opacity)
        _draw.poly(Q, True, fill=None, stroke=t.soft, width=0.8)
        if k > 0:
            _draw.polyline(Q[: k + 1], stroke=t.ink, width=self.width)
            _draw.line(o[0], o[1], Q[k][0], Q[k][1], stroke=t.ink, width=0.8)
            _draw.dot(Q[k][0], Q[k][1], 2.6, t.ink)
        _draw.dot(o[0], o[1], 2.0, t.soft)
