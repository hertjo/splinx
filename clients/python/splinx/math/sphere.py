r"""The Riemann sphere, with stereographic projection, the plane lifted onto the sphere, maps painted on it and the
flows of Möbius transformations.

Adding a point at infinity turns the complex plane into a sphere, on which poles become ordinary points and
Möbius transformations become motions. This module draws that sphere: stereographic projection and its inverse,
the plane lifted onto the sphere along its projection rays, complex functions painted on the sphere (infinity
included) with the colouring of :mod:`~splinx.math.domain`, and particles carried by the flows of Möbius
transformations. Grids from :mod:`~splinx.math.conformal` can be lifted onto it as well.

    sm.stereo((0, 0, -1))                                      # 0: the south pole
    sm.stereo_inv(1j); sm.stereo_inv(np.inf)                   # (0, 1, 0) and the north pole (0, 0, 1)
    R = sm.RiemannSphere(80, 0, 320, 270, f=lambda z: z**2)   # phase colours of f on the sphere
    sx.add(R)
    sx.play(sm.LiftToSphere(R), R.turn(az=-60, el=20))        # the plane rises onto the sphere
    flow = sm.MobiusFlow(R, a=-1, b=1, kind="loxodromic")       # particles spiral from a to b
    sx.add(flow); sx.play(flow.run(3), duration=6)

Convention: projection from the north pole $N = (0, 0, 1)$ onto the equatorial plane $Z = 0$, so

$$z = \frac{X + iY}{1 - Z}.$$

Then 0 is the south pole, the unit circle the equator, $\infty$ the north pole, and the upper half plane the half
sphere $Y > 0$. Lifting moves every point $p$ of the plane on the straight line through $N$ towards its image on
the sphere ($p$, its image and $N$ are collinear), so the picture is the projection run backwards.
"""
from __future__ import annotations

import numpy as np

from .. import draw as _draw
from ..anim.timeline import Animation, Together, Value
from .theme import T, _hex_rgb, phase_lut

__all__ = ["stereo", "stereo_inv", "RiemannSphere", "LiftToSphere", "SphereMap", "MobiusFlow", "mobius"]


# ---------------------------------------------------------------- the projection
def stereo(P):
    r"""Project points of the unit sphere to complex numbers, stereographically from the north pole.

    Points (…, 3) are projected from $N = (0, 0, 1)$ onto the plane $Z = 0$; $N$ itself goes to complex $\infty$."""
    P = np.asarray(P, float)
    X, Y, Z = P[..., 0], P[..., 1], P[..., 2]
    with np.errstate(all="ignore"):
        d = 1.0 - Z
        z = np.where(d > 1e-15, (X + 1j * Y) / np.where(d > 1e-15, d, 1.0), complex(np.inf, 0))
    return z[()] if z.ndim == 0 else z


def stereo_inv(z):
    r"""Lift complex numbers to points of the unit sphere, inverting the stereographic projection.

    Complex numbers ($\infty$ allowed) go to points (…, 3) of the unit sphere:

    $$z = x + iy \;\mapsto\; \frac{(2x,\; 2y,\; \lvert z\rvert^2 - 1)}{\lvert z\rvert^2 + 1}.$$"""
    z = np.asarray(z, complex)
    inf = ~np.isfinite(z)
    zz = np.where(inf, 0, z)
    r2 = np.abs(zz) ** 2
    P = np.stack([2 * zz.real, 2 * zz.imag, r2 - 1], -1) / (r2 + 1)[..., None]
    P[inf] = (0.0, 0.0, 1.0)
    return P


def mobius(M, z):
    r"""Apply the Möbius transformation of a 2×2 complex matrix on the extended complex plane.

    For ``M`` = [[a, b], [c, d]] the map is

    $$z \mapsto \frac{az + b}{cz + d},$$

    with $\infty \mapsto a/c$ and $-d/c \mapsto \infty$."""
    (a, b), (c, d) = np.asarray(M, complex)
    z = np.asarray(z, complex)
    inf = ~np.isfinite(z)
    zz = np.where(inf, 0, z)
    with np.errstate(all="ignore"):
        num, den = a * zz + b, c * zz + d
        w = np.where(np.abs(den) > 1e-300, num / np.where(np.abs(den) > 1e-300, den, 1), complex(np.inf, 0))
        at_inf = a / c if abs(c) > 1e-300 else complex(np.inf, 0)
    w = np.where(inf, at_inf, w)
    return w[()] if w.ndim == 0 else w


# ---------------------------------------------------------------- the sphere
def _rgb_of(c):
    return np.asarray(_hex_rgb(c) * 255, float)


class RiemannSphere:
    r"""The Riemann sphere in a panel, painted with a complex function and able to lift the plane onto itself, as a
    drawing function.

    In a W × H panel at (x, y) it draws a shaded sphere (z-buffered raster, one image) painted with the phase colours
    of ``f`` (``f`` None: plain), a hidden-line net of parallels and meridians (``grid``; the equator,
    $\lvert z\rvert = 1$, brighter), and the poles marked (``poles``: 0 at the south pole $S$, $\infty$ at the north
    pole $N$).

    ``lift`` (a Value from 0 to 1): 0 is the flat plane $Z = 0$ (the sphere's points at their projections), 1 the
    sphere; in between every point slides along its projection ray from $N$. :class:`LiftToSphere` animates it.
    ``az`` and ``el`` (Values, degrees) set the camera, and ``R.turn(az=…, el=…)`` moves it; ``az=-90, el=90`` looks
    straight down with x to the right and y up, matching a 2D plot with ``unit`` pt per unit centred on 0.

    ``curves`` are functions returning lists of complex polylines (plane coordinates), drawn lifted with the sphere
    and hidden where behind it; ``R.add_curves(G.lines_data, color)`` lifts a :class:`ConformalGrid`'s lines (an
    opacity may be a Value). ``opacity`` (0 to 100, or a Value) fades the painted surface.

    Colouring (as :func:`~splinx.math.domain.domain_color`): ``stops`` (the phase loop's colours), ``brightness``,
    ``modulus`` ("lines" or "shade" painted on the surface; default None, since :class:`SphereMap`'s net draws them
    as lines), ``base``, ``line_width``, ``strength``, ``phase_lines``, or ``colouring=sm.colouring(…)`` shared with
    the plane's colouring. Lines painted on the surface show when it is a sphere or the plane, not while lifting."""

    def __init__(self, x, y, w, h, f=None, az: float = -60.0, el: float = 22.0, unit: float | None = None,
                 lift: float = 1.0, grid: bool = True, poles: bool = True, n: int = 56, res="auto",
                 plane_extent: float | None = None, color: str | None = None, shade: float = 0.38,
                 net=None, grid_opacity: float = 55.0, opacity=100.0, stops=None, modulus=None,
                 base: float | None = None, line_width: float | None = None, strength: float | None = None,
                 phase_lines: int | None = None, brightness: float | None = None, colouring=None):
        from .domain import colouring_options
        self.colouring = colouring_options(type(self).__name__, {"modulus": None}, colouring, stops=stops,
                                           modulus=modulus, base=base, line_width=line_width, strength=strength,
                                           phase_lines=phase_lines, brightness=brightness)
        self.x, self.y, self.w, self.h = x, y, w, h
        self.f, self.n, self.res, self.shade = f, int(n), res, shade
        self.az, self.el = Value(az), Value(el)
        self.lift = Value(lift)
        self.unit = float(unit) if unit is not None else 0.36 * min(w, h)
        self.grid, self.poles, self.color, self.grid_opacity = grid, poles, color, grid_opacity
        self.extent = plane_extent if plane_extent is not None else 0.5 * np.hypot(w, h) / self.unit * 1.05
        self.opacity = opacity if isinstance(opacity, Value) else Value(opacity)
        self.curves: list = []
        self.extras: list = []  # functions (R, S, u) drawn last, with the scene of the frame (3D overlays)
        self.net = net
        self.S = None
        self._colors = None
        self._net = None
        psi = np.pi * np.arange(n + 1) / n
        psi[-1] = np.pi * (1 - 1e-7)
        phi = np.linspace(0, 2 * np.pi, 2 * n + 1)
        self._psi, self._phi = np.meshgrid(psi, phi, indexing="ij")
        self.__name__ = type(self).__name__

    # -- animations
    def turn(self, az: float | None = None, el: float | None = None, ease=None) -> Animation:
        """Move the camera to ``az`` / ``el`` (degrees)."""
        anims = [v.to(t, ease) for v, t in ((self.az, az), (self.el, el)) if t is not None]
        if not anims:
            raise ValueError("turn(az=…, el=…): give at least one")
        return anims[0] if len(anims) == 1 else Together(*anims, label="turn")

    def lift_to(self, u: float = 1.0, ease=None) -> Animation:
        return self.lift.to(u, ease)

    def project(self, P3):
        """Project 3D points (…, 3) to (pt (…, 2), visible (…)) in the frame being drawn."""
        P3 = np.asarray(P3, float)
        S = self.S
        flat = P3.reshape(-1, 3)
        X, Y, _ = S.proj(flat[:, 0], flat[:, 1], flat[:, 2])
        vis = S.visible(flat[:, 0], flat[:, 1], flat[:, 2], eps=self.EPS)
        return np.stack([X, Y], -1).reshape(P3.shape[:-1] + (2,)), vis.reshape(P3.shape[:-1])

    def rays(self, z, color: str | None = None, width: float = 0.6, opacity=45.0, dots: bool = True):
        """Show the projection rays of the plane points ``z``: faint lines from $N$ through each point to the plane,
        with a dot where the point is now (sliding along its ray as the plane lifts); they fade out as the lift ends.
        ``opacity``: a number or a Value."""
        z = np.asarray(z, complex)

        def draw(R, S, u):
            t = T()
            fade = 1.0 - min(1.0, max(0.0, (u - 0.8) / 0.2)) ** 2
            fade *= (float(opacity()) if callable(opacity) else opacity) / 45.0
            if fade <= 0.01:
                return
            N = np.array([0.0, 0.0, 1.0])
            ends = np.stack([z.real, z.imag, np.zeros(len(z))], 1)
            segs = []
            for e in ends:
                p = N[None] + (e - N)[None] * np.linspace(0, 1, 40)[:, None]
                segs += S.visible_runs(p[:, 0], p[:, 1], p[:, 2], eps=self.EPS)
            if segs:
                _draw.multi(segs, stroke=color or t.soft, width=width, fill=None, opacity=45.0 * fade)
            if dots:
                pts, vis = R.project(R.lifted(z, u))
                if vis.any():
                    _draw.dots(pts[vis], 2.6, color or t.lilac, opacity=min(100.0, 100 * fade))
        self.extras.append(draw)
        return self

    def add_curves(self, fn, color: str | None = None, width: float = 0.9, opacity=90.0):
        """Draw ``fn()`` (a list of complex polylines in the plane) lifted with the sphere (``opacity``: a number
        or a Value)."""
        self.curves.append((fn, color, width, opacity))
        return self

    # -- geometry
    def _limit(self, u: float) -> float:
        r"""The plane's radius shown at lift $u$: the panel's extent at 0, growing without bound as $u \to 1$ while the
        rim, lifted, closes in on $N$ (points come in over the rim along their rays); the whole sphere at 1."""
        if u >= 0.999:
            return np.inf
        return self.extent / np.sqrt(max(1.0 - u, 1e-6))

    def lifted(self, z, u: float | None = None):
        r"""3D positions of plane points ``z`` at lift $u$ (default now): $(1 - u)\,(z, 0) + u\,\sigma^{-1}(z)$, with
        $\sigma^{-1}$ the inverse projection :func:`stereo_inv`."""
        u = float(self.lift()) if u is None else u
        z = np.asarray(z, complex)
        S = stereo_inv(z)
        zz = np.where(np.isfinite(z), z, 0)
        Pl = np.stack([zz.real, zz.imag, np.zeros(z.shape)], -1)
        return (1 - u) * Pl + u * S if u < 1 else S

    def _surface(self, u):
        rmax = self._limit(u)
        psi = np.minimum(self._psi, 2 * np.arctan(rmax)) if np.isfinite(rmax) else self._psi
        r = np.tan(psi / 2)
        z = r * np.exp(1j * self._phi)
        P = self.lifted(z, u)
        return P[..., 0], P[..., 1], P[..., 2], z

    def colors(self):
        """Vertex colours $(n + 1, 2n + 1, 3)$: the phase colours of $f$ at the vertices' plane points (cached)."""
        if self._colors is None:
            z = np.tan(self._psi / 2) * np.exp(1j * self._phi)
            if self.f is None:
                c = _rgb_of(self.color or T().grid)
                self._colors = np.broadcast_to(c, z.shape + (3,)).copy()
            else:
                with np.errstate(all="ignore"):
                    w = np.asarray(self.f(z), complex)
                o = self.colouring
                lut = phase_lut(256, o["stops"]).astype(float)
                k = (np.mod(np.angle(w), 2 * np.pi) * (256 / (2 * np.pi))).astype(int) % 256
                c = lut[k] * o["brightness"]
                c[~np.isfinite(w)] = lut[0] * o["brightness"]
                self._colors = c
        return self._colors

    MESH_RES = 0.85  # the sheet between plane and sphere (moving) is rasterised at this fraction of the resolution

    def _mode(self, u: float) -> str:
        if u >= 0.999:
            return "sphere"
        if u <= 0.001 and abs(np.sin(np.radians(float(self.el())))) > 0.08:
            return "plane"
        return "mesh"

    def scene(self, scale: float = 1.0):
        r"""A Scene3D for the camera now (the data box $\pm 1$; ``scale``: of the resolution)."""
        from ..three.scene import Scene3D
        B = 1.0
        rad = np.sqrt(3) / 2
        m = 0
        zoom = self.unit * 2 * B * 2 * rad / min(self.w - 2 * m, self.h - 2 * m)
        res = self.res
        if res == "auto":
            from .domain import _auto_res
            res = _auto_res()
        res = res * scale
        return Scene3D(self.w, self.h, az=float(self.az()), el=float(self.el()), box=((-B, B),) * 3,
                       aspect=(1, 1, 1), res=res, margin=m, zoom=zoom, ox=self.x, oy=self.y, fit="sphere")

    # -- drawing
    def _segs3d(self, S, P3, color, width, opacity):
        """Polylines in 3D (list of (k, 3)) drawn where visible, as one path (visibility for all points at once)."""
        P3 = [p for p in P3 if len(p) >= 2]
        if not P3:
            return
        lens = np.array([len(p) for p in P3])
        A = np.concatenate(P3)
        vis = S.visible(A[:, 0], A[:, 1], A[:, 2], eps=self.EPS)
        X, Y, _ = S.proj(A[:, 0], A[:, 1], A[:, 2])
        pts = np.stack([X, Y], 1)
        # a run: consecutive visible points of one polyline
        first = np.zeros(len(A), bool)
        first[np.r_[0, np.cumsum(lens)[:-1]]] = True
        link = vis[1:] & vis[:-1] & ~first[1:]
        starts = np.flatnonzero(vis & ~np.r_[False, link])
        ends = np.flatnonzero(vis & ~np.r_[link, False])
        runs = [pts[a:b + 1] for a, b in zip(starts.tolist(), ends.tolist()) if b > a]
        if runs:
            _draw.multi(runs, stroke=color, width=width, fill=None, opacity=opacity)

    def _grid_lines(self, u):
        rmax = self._limit(u)
        lines, eq = [], []
        t = np.linspace(0, 2 * np.pi, 121)
        for k in range(1, 12):
            psi = np.pi * k / 12
            r = np.tan(psi / 2)
            if r > rmax:
                continue
            (eq if k == 6 else lines).append(r * np.exp(1j * t))
        s = np.linspace(0, 1, 90)
        for j in range(12):
            a = np.pi * j / 6
            r = np.tan(np.minimum(s * np.pi * 0.999, 2 * np.arctan(rmax) if np.isfinite(rmax) else np.pi) / 2)
            lines.append(r * np.exp(1j * a))
        return lines, eq

    def draw_surface(self, S, u):
        """The sphere ($u = 1$) or the flat plane ($u = 0$) traced per pixel (exact colours, a smooth rim, the z-buffer
        filled for hidden lines); the sheet in between rasterised as a mesh."""
        op = float(self.opacity())
        if op <= 0.5:
            return
        mode = self._mode(u)
        if mode != "mesh":
            self._pixels(S, mode)
        else:
            X, Y, Z, _ = self._surface(u)
            S.surface(X, Y, Z, colors=self.colors(), shade=self.shade if u > 0.02 else self.shade * u / 0.02,
                      smooth=(1, 1), light=self.LIGHT)
            _soften_edges(S.img)
        if op < 99.5:
            S.img[..., 3] = (S.img[..., 3].astype(np.float32) * op / 100).astype(np.uint8)
        _draw.image(S.img, self.x, self.y, self.w, self.h, "sphere", smooth=True)

    LIGHT = (0.35, -0.45, 0.85)
    EPS = 0.045  # hidden-line tolerance (box units): lines on a sheet seen at a grazing angle stay whole

    def _pixels(self, S, kind):
        h, w = S.zb.shape
        res = S.res
        k = 2.0 / S.s  # data units per pt (the box is ±1)
        a = ((np.arange(w) + 0.5) / res - S.c[0]) * k
        b = -((np.arange(h) + 0.5) / res - S.c[1]) * k
        A, Bm = np.meshgrid(a, b)
        px = k / res  # one pixel in data units
        if kind == "sphere":
            r2 = A * A + Bm * Bm
            inside = r2 < (1 + px) ** 2
            t = np.sqrt(np.clip(1 - r2, 0, None))
            X = A[..., None] * S.R + Bm[..., None] * S.U + t[..., None] * S.D
            N = X
            alpha = np.clip((1 - np.sqrt(r2)) / px + 0.5, 0, 1)
            z = stereo(np.where(inside[..., None], X / np.maximum(np.linalg.norm(X, axis=-1, keepdims=True), 1e-12), 0))
            depth = t
        else:
            X0 = A[..., None] * S.R + Bm[..., None] * S.U
            t = -X0[..., 2] / S.D[2]
            X = X0 + t[..., None] * S.D
            z = X[..., 0] + 1j * X[..., 1]
            rr = np.abs(z)
            inside = rr <= self.extent
            alpha = np.clip((self.extent - rr) / (px / max(abs(S.D[2]), 0.1)) + 0.5, 0, 1)
            N = np.broadcast_to(np.array([0.0, 0.0, 1.0 if S.D[2] > 0 else -1.0]), X.shape)
            depth = t
        if self.f is None:
            col = np.broadcast_to(_rgb_of(self.color or T().grid), (h, w, 3)).astype(np.float32)
        else:
            from .domain import colorize
            with np.errstate(all="ignore"):
                fw = np.asarray(self.f(np.where(inside, z, 0)), complex)
            fw = np.where(inside, fw, np.nan)
            o = self.colouring
            col = colorize(fw, o["modulus"], o["base"], o["line_width"], o["strength"], o["phase_lines"],
                           o["brightness"], o["stops"])
        L = np.array(self.LIGHT, float)
        L /= np.linalg.norm(L)
        Hv = (L + S.D) / np.linalg.norm(L + S.D)
        lam = np.clip(N @ L, 0, 1)
        spec = np.clip(N @ Hv, 0, 1) ** 24
        sh = self.shade
        out = np.clip(col * ((1 - sh) + sh * lam)[..., None] + 255 * 0.18 * spec[..., None], 0, 255)
        img = S.img
        img[..., :3] = np.where(inside[..., None], out, 0).astype(np.uint8)
        img[..., 3] = np.where(inside, alpha * 255, 0).astype(np.uint8)
        S.zb[...] = np.where(inside, depth / 2.0, -np.inf)  # the scene's depth: data along D over the box size

    def draw_overlays(self, S, u):
        t = T()
        if self.grid:
            lines, eq = self._grid_lines(u)
            self._segs3d(S, [self.lifted(c, u) for c in lines], t.ink, 0.45, self.grid_opacity * 0.6)
            self._segs3d(S, [self.lifted(c, u) for c in eq], t.ink, 0.8, self.grid_opacity)
        if self.net is not None:
            self.draw_net(S, u)
        rmax = self._limit(u)
        for fn, col, w, op in self.curves:
            op = float(op()) if callable(op) else op
            if op <= 0.5:
                continue
            polys = []
            for c in fn():
                c = np.asarray(c, complex)
                if len(c) < 2:
                    continue
                keep = np.abs(c) <= rmax
                # runs of points within the shown part of the plane
                idx = np.flatnonzero(np.diff(np.r_[0, keep.astype(int), 0]))
                for a, b in zip(idx[::2], idx[1::2]):
                    if b - a >= 2:
                        polys.append(self.lifted(c[a:b], u))
            self._segs3d(S, polys, col or t.ink, w, op)
        for fn in self.extras:
            fn(self, S, u)
        if self.poles and u > 0.9:
            a = min(1.0, (u - 0.9) * 10)
            for P3, lab in (((0, 0, -1), "0"), ((0, 0, 1), r"\infty")):
                vis = S.visible(*[np.array([c]) for c in P3], eps=0.03)[0]
                if not vis:
                    continue
                X, Y, _ = S.proj(*[np.array([c]) for c in P3])
                _draw.dots([(float(X[0]), float(Y[0]))], 2.4, t.lilac, opacity=100 * a)
                from ._glyphs import label
                label(f"${lab}$", float(X[0]) + 5, float(Y[0]) - 4, 10, t.lilac, opacity=100 * a)

    def draw_net(self, S, u):
        r"""Modulus lines $\lvert f\rvert = 2^k$ and isochromatic lines $\arg f = k\pi/6$ of $f$, on the sphere's mesh,
        lifted with it (each point of a line between the two mesh vertices it was cut from, so it lies on the surface
        drawn)."""
        if self.f is None:
            return
        net = self.net_segments()
        X, Y, Z, _ = self._surface(u)
        V3 = np.stack([X.ravel(), Y.ravel(), Z.ravel()], 1)
        rmax = self._limit(u)
        lim = 2 * np.arctan(rmax) if np.isfinite(rmax) else 4.0
        psi = self._psi.ravel()
        t = T()
        from .linalg import _segments
        fade = float(self.opacity()) / 100
        if fade <= 0.005:
            return
        for key, w, op in (("modulus", 0.7, 55.0 * fade), ("phase", 0.5, 35.0 * fade)):
            ea, eb, tt = net[key]  # (k, 2) vertex pairs per end, (k, 2) parameters
            if not len(tt):
                continue
            keep = (psi[ea] <= lim).all(1) & (psi[eb] <= lim).all(1)
            ea, eb, tt = ea[keep], eb[keep], tt[keep]
            Q = V3[ea] + (V3[eb] - V3[ea]) * tt[..., None]  # (k, 2, 3)
            vis = S.visible(Q[..., 0].ravel(), Q[..., 1].ravel(), Q[..., 2].ravel(), eps=self.EPS).reshape(-1, 2).all(1)
            Q = Q[vis]
            if not len(Q):
                continue
            Xp, Yp, _ = S.proj(Q[..., 0], Q[..., 1], Q[..., 2])
            _segments(np.stack([Xp, Yp], -1), stroke=t.bg, width=w, fill=None, opacity=op)

    def net_segments(self):
        """{"modulus", "phase"}: the net lines as mesh edges and parameters ((k, 2) vertex index pairs for each
        end: a, b; t) (cached)."""
        if self._net is None:
            n1, n2 = self._psi.shape
            idx = np.arange(n1 * n2).reshape(n1, n2)
            a, b, c, d = idx[:-1, :-1].ravel(), idx[1:, :-1].ravel(), idx[1:, 1:].ravel(), idx[:-1, 1:].ravel()
            F = np.concatenate([np.stack([a, b, c], 1), np.stack([a, c, d], 1)])
            z = np.tan(self._psi / 2) * np.exp(1j * self._phi)
            with np.errstate(all="ignore"):
                w = np.asarray(self.f(z), complex).ravel()
                L = np.log2(np.abs(w))
                u = w / np.abs(w)
            fin = np.isfinite(L) & np.isfinite(u)
            Ff = F[fin[F].all(1)]
            L = np.where(fin, L, 0)
            u = np.where(fin, u, 0)
            levels = self.net if isinstance(self.net, (list, tuple)) else range(-6, 7)
            mod = [_edge_segments(Ff, L - lv) for lv in levels]
            ph = []
            for k in range(12):
                th = -np.pi + np.pi * k / 6
                ph.append(_edge_segments(Ff, u.imag * np.cos(th) - u.real * np.sin(th),
                                         u.real * np.cos(th) + u.imag * np.sin(th)))

            def cat(parts):
                if not parts:
                    return (np.zeros((0, 2), int), np.zeros((0, 2), int), np.zeros((0, 2)))
                return tuple(np.concatenate([p[i] for p in parts]) for i in range(3))
            self._net = {"modulus": cat(mod), "phase": cat(ph)}
        return self._net

    def __call__(self):
        u = float(self.lift())
        S = self.S = self.scene(self.MESH_RES if self._mode(u) == "mesh" else 1.0)
        self.draw_surface(S, u)
        self.draw_overlays(S, u)


class SphereMap(RiemannSphere):
    r"""A complex function painted on the Riemann sphere with its net of modulus and phase lines, infinity included.

    The phase colours of ``f`` are painted with its net on the sphere: modulus lines $\lvert f\rvert = 2^k$ (darker)
    and isochromatic lines $\arg f = k\pi/6$. For example $z^2$ shows the colour loop twice round 0 and twice round
    $\infty$. It is a :class:`RiemannSphere` with ``f`` and ``net=True`` (levels: a list)."""

    def __init__(self, x, y, w, h, f, net=True, grid: bool = False, **kw):
        super().__init__(x, y, w, h, f=f, grid=grid, net=net, **kw)


class LiftToSphere(Animation):
    """Animate the plane rising onto the Riemann sphere along the projection rays.

    Every point slides along its projection ray from $N$ to its image on the sphere ``R`` (``R.lift`` from 0 to 1;
    ``down=True``: back to the plane)."""

    def __init__(self, R: RiemannSphere, down: bool = False, ease=None):
        self.R, self.ease = R, ease
        self.v = R.lift
        self.target = 0.0 if down else 1.0

    @property
    def label(self) -> str:
        return "LiftToSphere"

    def update(self, u):
        a = float(self.v._now)
        self.v._now = a + (self.target - a) * u

    def draw(self, u):
        pass


def _soften_edges(img):
    """Antialias a z-buffered raster's silhouette in place: colours spread one pixel outward, then the alpha
    channel box-blurred (3×3), so edges blend instead of stepping."""
    a = img[..., 3]
    out = a == 0
    rgb = img[..., :3]
    for ax, sh in ((0, 1), (0, -1), (1, 1), (1, -1)):
        na = np.roll(a, sh, ax)
        take = out & (na > 0)
        if take.any():
            rgb[take] = np.roll(rgb, sh, ax)[take]
    f = a.astype(np.float32)
    p = np.pad(f, 1, mode="edge")
    acc = sum(p[1 + dy:p.shape[0] - 1 + dy, 1 + dx:p.shape[1] - 1 + dx] for dy in (-1, 0, 1) for dx in (-1, 0, 1))
    img[..., 3] = (acc / 9).astype(np.uint8)


def _edge_segments(F, s, cond=None):
    """Marching triangles on vertex values ``s`` (zero level), as mesh edges: (ea, eb, t), each (k, 2). End $j$ of
    segment $i$ is at $V_{a} + t_{ij}(V_{b} - V_{a})$ with $a$ = ``ea[i, j]``, $b$ = ``eb[i, j]``; ``cond`` ($> 0$ at
    the crossing) filters."""
    v = s[F]
    up = v >= 0
    ea, eb, ts, ok = [], [], [], []
    for i, j in ((0, 1), (1, 2), (2, 0)):
        cross = up[:, i] != up[:, j]
        with np.errstate(all="ignore"):
            t = np.where(cross, v[:, i] / (v[:, i] - v[:, j]), 0.0)
        if cond is not None:
            c = cond[F[:, i]] + (cond[F[:, j]] - cond[F[:, i]]) * t
            cross &= c > 0
        ea.append(F[:, i])
        eb.append(F[:, j])
        ts.append(t)
        ok.append(cross)
    ok = np.stack(ok, 1)
    two = ok.sum(1) == 2
    o = ok[two]
    first = np.argmax(o, 1)
    second = 2 - np.argmax(o[:, ::-1], 1)
    EA, EB, TT = (np.stack(x, 1)[two] for x in (ea, eb, ts))
    r = np.arange(len(EA))
    pick = lambda M: np.stack([M[r, first], M[r, second]], 1)  # noqa: E731
    return pick(EA), pick(EB), pick(TT)


# ---------------------------------------------------------------- Möbius flows
class MobiusFlow:
    r"""The flow of a one-parameter group of Möbius transformations with two given fixed points, as moving particles.

    The fixed points are ``a`` and ``b`` ($\infty$ allowed). The flow is

    $$M_t = T^{-1} \circ (w \mapsto k^t w) \circ T, \qquad T(z) = \frac{z - a}{z - b}, \qquad k = e^{\rho + i\theta}.$$

    ``kind``:

    - "elliptic" ($\rho = 0$): points circle the fixed points, a rotation of the sphere when $a$ and $b$ are
      antipodal;
    - "hyperbolic" ($\theta = 0$): points stream out of $a$ and into $b$ (the other way for $\rho < 0$);
    - "loxodromic" (both): spirals out of $a$ into $b$;
    - or give ``rho`` and ``theta`` (per unit of $t$).

    As a drawing function it shows particles (``n`` seeds spread evenly over the sphere) at $M_t(\text{seed})$ with
    fading trails ``trail`` units of $t$ long, on a :class:`RiemannSphere` (hidden behind it) or on a 2D plot ``P``
    (clipped to its window), with the fixed points dotted lilac. ``flow.t`` is a Value; ``flow.run(T)`` is an
    animation to $t = T$; ``flow.map(z, t)`` is $M_t(z)$ and ``flow.matrix(t)`` its matrix."""

    KINDS = {"elliptic": (0.0, 1.6), "hyperbolic": (0.9, 0.0), "loxodromic": (0.6, 1.6)}

    def __init__(self, target, a=-1.0, b=1.0, kind: str = "loxodromic", rho: float | None = None,
                 theta: float | None = None, n: int = 160, trail: float = 0.35, color: str | None = None,
                 size: float = 1.7, seeds=None):
        if kind not in self.KINDS:
            raise ValueError(f"kind: one of {', '.join(self.KINDS)}")
        r0, t0 = self.KINDS[kind]
        self.rho = r0 if rho is None else float(rho)
        self.theta = t0 if theta is None else float(theta)
        self.target, self.a, self.b, self.kind = target, complex(a), complex(b), kind
        self.trail, self.color, self.size = trail, color, size
        self.t = Value(0.0)
        if seeds is None:
            i = np.arange(n) + 0.5
            zc = 1 - 2 * i / n
            ph = np.pi * (1 + 5 ** 0.5) * i
            r = np.sqrt(1 - zc * zc)
            seeds = stereo(np.stack([r * np.cos(ph), r * np.sin(ph), zc], 1))
        self.seeds = np.asarray(seeds, complex)
        self.__name__ = "MobiusFlow"

    def matrix(self, t: float) -> np.ndarray:
        """The 2×2 complex matrix of $M_t$ (determinant 1)."""
        k = np.exp((self.rho + 1j * self.theta) * t)
        a, b = self.a, self.b
        if not np.isfinite(b):
            Tm = np.array([[1, -a], [0, 1]], complex)
        elif not np.isfinite(a):
            Tm = np.array([[0, 1], [1, -b]], complex)
        else:
            Tm = np.array([[1, -a], [1, -b]], complex)
        D = np.array([[np.sqrt(k), 0], [0, 1 / np.sqrt(k)]], complex)
        M = np.linalg.solve(Tm, D @ Tm)
        return M / np.sqrt(np.linalg.det(M))

    def map(self, z, t: float | None = None):
        """$M_t(z)$ ($t$ default now)."""
        return mobius(self.matrix(float(self.t()) if t is None else t), z)

    def run(self, T: float, ease="linear") -> Animation:
        return self.t.to(float(T), ease)

    def draw(self):
        t = T()
        col = self.color or t.ink
        now = float(self.t())
        steps = np.linspace(max(0.0, now - self.trail), now, 7)
        Z = np.stack([mobius(self.matrix(s), self.seeds) for s in steps], 0)  # (7, n)
        R = self.target
        if isinstance(R, RiemannSphere):
            S = R.S
            if S is None:
                return
            u = float(R.lift())
            P3 = R.lifted(Z, u)  # (7, n, 3)
            vis = S.visible(P3[..., 0].ravel(), P3[..., 1].ravel(), P3[..., 2].ravel(), eps=0.02).reshape(Z.shape)
            X, Y, _ = S.proj(P3[..., 0], P3[..., 1], P3[..., 2])
            pts = np.stack([X, Y], -1)
            fixed = [p for p in (self.a, self.b)]
            F3 = R.lifted(np.array(fixed), u)
            fv = S.visible(F3[:, 0], F3[:, 1], F3[:, 2], eps=0.03)
            FX, FY, _ = S.proj(F3[:, 0], F3[:, 1], F3[:, 2])
            fpts = [(float(x), float(y)) for x, y, v in zip(FX, FY, fv) if v]
        else:
            P = R
            ok = np.isfinite(Z)
            Zc = np.where(ok, Z, 0)
            pts = np.stack([P.X(Zc.real), P.Y(Zc.imag)], -1)
            vis = ok & (Zc.real >= P.xa) & (Zc.real <= P.xb) & (Zc.imag >= P.ya) & (Zc.imag <= P.yb)
            fpts = [(float(P.X(p.real)), float(P.Y(p.imag))) for p in (self.a, self.b)
                    if np.isfinite(p) and P.xa <= p.real <= P.xb and P.ya <= p.imag <= P.yb]
        # trails: older pieces fainter, one path per age
        for k in range(len(steps) - 1):
            seg_ok = vis[k] & vis[k + 1]
            d = np.hypot(*(pts[k + 1] - pts[k]).T)
            seg_ok &= d < 40
            if seg_ok.any():
                from .linalg import _segments
                S2 = np.stack([pts[k][seg_ok], pts[k + 1][seg_ok]], 1)
                _segments(S2, stroke=col, width=self.size * 0.6, fill=None, opacity=12 + 50 * (k + 1) / len(steps))
        last = vis[-1]
        if last.any():
            _draw.dots(pts[-1][last], self.size, col, opacity=95)
        if fpts:
            _draw.dots(fpts, 5.0, t.lilac, opacity=28)
            _draw.dots(fpts, 2.4, t.lilac)

    def __call__(self):
        self.draw()
