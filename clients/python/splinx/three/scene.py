"""Shaded 3D surfaces with hidden lines, computed in Python, and camera paths for animating them.

This module is the pack's own 3D renderer for mathematical figures: surfaces over grids, curves and points in space,
axes, arrows and splats, all seen through an orthographic camera. Use it when the picture is data or a formula
rather than an editable object (for those, see the live solids of :mod:`splinx.three.live`). Its cameras and camera
paths make the same scene into a smooth animation.

Shaded surfaces are rasterized into a z-buffer (numpy) and placed as one image; mesh lines, curves, points and the
axis box are drawn as vector paths, cut into the runs the z-buffer says are visible. The camera is orthographic,
given by azimuth / elevation in degrees:

    S = sx.Scene3D(W, H, az=-60, el=25, box=((x0, x1), (y0, y1), (z0, z1)), ox=x, oy=y)
    S.surface(X, Y, Z)              # grid arrays; colours from a colour map of Z unless colors=(n, m, 3) is given
    S.floor()                       # back faces of the box (hairlines), before the image
    S.place()                       # the shaded image
    S.mesh(X, Y, Z)                 # grid lines, visible parts only
    S.lines([(xs, ys, zs)], col)    # any curves, visible parts only
    S.axes_labels("$x$", "$y$", "$z$")
    S.axes(planes="xy")             # lines with cone tips, ticks, numbers, names; after place()
    S.arrows(starts, ends, color)   # 3D arrows (shaft + cone): z-buffered before place(), render="vector" after

For an animation, build the scene from a camera: ``Scene3D(W, H, camera=orbit(t), box=…, fit="sphere")``.
``fit="sphere"`` scales by the box's bounding sphere, so the size stays put while the camera turns (the default
``fit="box"`` fills the frame at each angle, which pumps the zoom during an orbit).
"""
from __future__ import annotations

from dataclasses import dataclass

import numpy as np

from .. import draw as _d

__all__ = ["Camera", "Scene3D", "camera_path", "orbit"]


# ---------------------------------------------------------------- cameras
@dataclass(frozen=True)
class Camera:
    """Where a scene is seen from, given by azimuth and elevation in degrees, a zoom and a shift of the picture in pt."""

    az: float = -60.0
    el: float = 25.0
    zoom: float = 1.0
    shift: tuple = (0.0, 0.0)

    def _vec(self):
        return np.array([self.az, self.el, self.zoom, self.shift[0], self.shift[1]], float)


def _cam(v) -> Camera:
    return Camera(float(v[0]), float(v[1]), float(v[2]), (float(v[3]), float(v[4])))


def key_spline(ts, P, t: float, monotone: bool = False) -> np.ndarray:
    """Evaluate a smooth cubic curve through key values at a given time, holding still where keys repeat.

    The value at ``t`` (between ``ts[0]`` and ``ts[-1]``) lies on a cubic Hermite curve through keys ``P[j]`` (rows)
    at times ``ts[j]``, with cardinal (Catmull–Rom) tangents for uneven key times, zero at the first and last key. Each component
    holds exactly between two keys where it is equal (its tangents there are zero, so it doesn't drift). With
    ``monotone``, every component also stops at keys where it turns and its tangents are limited (Fritsch–Carlson),
    so it never overshoots a key between two others."""
    i = int(np.searchsorted(ts, t, side="right") - 1)
    n = len(ts)

    def tangent(j):
        if j == 0 or j == n - 1:
            return np.zeros(P.shape[1])
        m = (P[j + 1] - P[j - 1]) / (ts[j + 1] - ts[j - 1])
        a, b = P[j] - P[j - 1], P[j + 1] - P[j]
        m = np.where((a == 0) | (b == 0), 0.0, m)  # a hold on either side: no drift into it
        if monotone:
            da, db = a / (ts[j] - ts[j - 1]), b / (ts[j + 1] - ts[j])
            m = np.where(da * db <= 0, 0.0, np.sign(m) * np.minimum(np.abs(m), 3 * np.minimum(np.abs(da), np.abs(db))))
        return m

    h = ts[i + 1] - ts[i]
    s = (t - ts[i]) / h
    h00, h10, h01, h11 = 2 * s**3 - 3 * s**2 + 1, s**3 - 2 * s**2 + s, -2 * s**3 + 3 * s**2, s**3 - s**2
    return h00 * P[i] + h10 * h * tangent(i) + h01 * P[i + 1] + h11 * h * tangent(i + 1)


def camera_path(keys, t: float, monotone: bool = False) -> Camera:
    """Return the camera at time ``t`` on a smooth path through key cameras ``[(t0, Camera), (t1, Camera), …]``.

    The path passes through every key, with continuous velocity in between and zero velocity at the first and last
    key (it eases in and out). Two equal keys in a row hold the camera still between them (each value equal on
    both sides of a key holds on its own: an azimuth can stay while the zoom changes). ``monotone``: no value
    overshoots a key either (it stops at keys where it turns). Azimuths are not wrapped: going from $-60$ to
    $300$ turns a full circle.
    """
    keys = sorted(keys, key=lambda k: k[0])
    if not keys:
        return Camera()
    ts = np.array([k[0] for k in keys], float)
    P = np.array([(k[1] if isinstance(k[1], Camera) else Camera(*k[1:]))._vec() for k in keys])
    if t <= ts[0] or len(keys) == 1:
        return _cam(P[0])
    if t >= ts[-1]:
        return _cam(P[-1])
    return _cam(key_spline(ts, P, t, monotone))


def orbit(t: float, az0: float = -60.0, turns: float = 1.0, el: float = 25.0, bob: float = 0.0, zoom: float = 1.0) -> Camera:
    """Return a camera that circles the scene around the vertical axis, for turntable animations.

    The camera turns ``turns`` times around the $z$ axis as ``t`` goes from 0 to 1, starting at ``az0``. ``bob``:
    the elevation swings up and down by ``bob`` degrees once per turn. It loops seamlessly for whole ``turns``."""
    a = 2 * np.pi * turns * t
    return Camera(az0 + 360.0 * turns * t, el + bob * np.sin(a), zoom)


# ---------------------------------------------------------------- the scene
def _box_blur(a, size):
    """Mean over a (rows, cols) window with edge padding (scipy.ndimage.uniform_filter, mode="nearest")."""
    for axis, k in enumerate(size):
        if k <= 1:
            continue
        r = k // 2
        pad = [(0, 0)] * a.ndim
        pad[axis] = (r, k - 1 - r)
        c = np.cumsum(np.pad(a, pad, mode="edge"), axis=axis, dtype=float)
        c = np.concatenate([np.zeros_like(np.take(c, [0], axis=axis)), c], axis=axis)
        n = a.shape[axis]
        a = (np.take(c, np.arange(k, n + k), axis=axis) - np.take(c, np.arange(0, n), axis=axis)) / k
    return a


# Materials for the camera-relative lighting (``material=`` on surfaces, solids and sm.draw_mesh): diffuse kd, specular
# ks with its shininess, fresnel (reflection at grazing angles), rim light, wrap (light reaching round the terminator,
# as through paper), ambient, metal (highlights take the surface's colour) and emissive (lit from within).
MATERIALS3D = {
    "matte": dict(kd=1.0, ks=0.0, shine=8, fresnel=0.0, rim=0.0, wrap=0.0, ambient=0.3),
    "plastic": dict(kd=0.9, ks=0.5, shine=48, fresnel=0.08, rim=0.12, wrap=0.0, ambient=0.25),
    "ceramic": dict(kd=0.85, ks=0.7, shine=120, fresnel=0.25, rim=0.12, wrap=0.05, ambient=0.25),
    "metal": dict(kd=0.35, ks=1.0, shine=60, fresnel=0.35, rim=0.2, wrap=0.0, ambient=0.18, metal=1.0),
    "glass": dict(kd=0.3, ks=1.0, shine=180, fresnel=0.85, rim=0.45, wrap=0.0, ambient=0.2),
    "paper": dict(kd=0.95, ks=0.04, shine=6, fresnel=0.0, rim=0.05, wrap=0.4, ambient=0.36),
    "glow": dict(kd=0.0, ks=0.0, shine=8, fresnel=0.0, rim=0.6, wrap=0.0, ambient=0.0, emissive=0.9),
}


def _unit(v):
    v = np.asarray(v, float)
    return v / (np.linalg.norm(v) or 1.0)


class Scene3D:
    """A 3D scene in a panel of the page, with shaded surfaces in a depth buffer and vector lines cut where hidden.

    The panel is ``W`` by ``H`` pt at ``(ox, oy)`` of the document and shows the box
    ``((x0, x1), (y0, y1), (z0, z1))``.

    ``aspect``: the drawn proportions of the box; ``res``: z-buffer pixels per pt; ``margin``: pt kept free around
    the box; ``camera`` (a :class:`Camera`) overrides az / el / zoom / shift; ``fit``: "box" fills the panel at this
    angle, "sphere" uses the same scale at every angle (for camera moves).
    """

    def __init__(self, W, H, az=-60.0, el=25.0, box=((0, 1), (0, 1), (0, 1)), aspect=(1.0, 1.0, 0.6), res=None,
                 margin=12, zoom=1.0, shift=(0, 0), ox=0, oy=0, camera: Camera | None = None, fit="box"):
        if camera is not None:
            az, el, zoom, shift = camera.az, camera.el, camera.zoom, camera.shift
        if fit not in ("box", "sphere"):
            raise ValueError(f'fit must be "box" or "sphere", not {fit!r}')
        if res is None:  # 3 pixels per pt (fewer in a quick preview: sx.quick)
            res = 3.0 * _d.raster_scale()
        self.W, self.H, self.res = W, H, res
        self.ox, self.oy = ox, oy
        self.box = [tuple(map(float, b)) for b in box]
        self.aspect = np.array(aspect, float)
        a, e = np.radians(az), np.radians(el)
        self.D = np.array([np.cos(e) * np.cos(a), np.cos(e) * np.sin(a), np.sin(e)])  # towards the viewer
        R = np.cross([0, 0, 1.0], self.D)
        if np.linalg.norm(R) < 1e-9:  # straight down or up: keep the azimuth's orientation
            R = np.array([-np.sin(a), np.cos(a), 0.0])
        self.R = R / np.linalg.norm(R)
        self.U = np.cross(self.D, self.R)
        C = (np.array([[x, y, z] for x in (0, 1) for y in (0, 1) for z in (0, 1)], float) - 0.5) * self.aspect
        u, v = C @ self.R, C @ self.U
        if fit == "sphere":
            rad = np.linalg.norm(self.aspect) / 2
            s = min(W - 2 * margin, H - 2 * margin) / (2 * rad) * zoom
            self.c = np.array([W / 2 + shift[0], H / 2 + shift[1]])
        else:
            s = min((W - 2 * margin) / (u.max() - u.min()), (H - 2 * margin) / (v.max() - v.min())) * zoom
            self.c = np.array([W / 2 - s * (u.max() + u.min()) / 2 + shift[0], H / 2 + s * (v.max() + v.min()) / 2 + shift[1]])
        self.s = s
        self.img = np.zeros((int(H * res), int(W * res), 4), np.uint8)
        self.zb = np.full((int(H * res), int(W * res)), -np.inf)

    # -- lighting
    def lit(self, N, colors, material="plastic", env="#9FD8FF"):
        """``colors`` (…, 3, 0–255) lit by ``material`` (a name in ``MATERIALS3D`` or a dict of its keys) with
        lights that move with the camera: a key light from the upper left, a softer fill from the right and a back
        light for rims; ``N`` unit normals (in the box's normalized space, as :meth:`norm` gives), turned to face
        the viewer. ``env``: the colour reflections and rims pick up."""
        m = {**MATERIALS3D["plastic"], **(MATERIALS3D[material] if isinstance(material, str) else material)}
        N = np.asarray(N, float)
        N = N * np.where(N @ self.D < 0, -1.0, 1.0)[..., None]
        base = np.asarray(colors, float)
        key = _unit(-0.45 * self.R + 0.55 * self.U + 0.7 * self.D)
        fill = _unit(0.6 * self.R - 0.1 * self.U + 0.5 * self.D)
        w = m["wrap"]
        lam = lambda L: np.clip((N @ L + w) / (1 + w), 0, 1)  # noqa: E731
        diffuse = m["kd"] * (lam(key) + 0.35 * lam(fill))
        ambient = m["ambient"] * (0.75 + 0.25 * (N @ self.U))
        nv = np.clip(N @ self.D, 0, 1)
        spec = m["ks"] * (np.clip(N @ _unit(key + self.D), 0, 1) ** m["shine"]
                          + 0.3 * np.clip(N @ _unit(fill + self.D), 0, 1) ** m["shine"])
        edge = 1 - nv
        fres = m["fresnel"] * edge ** 4
        rim = m["rim"] * edge ** 3
        envc = np.array([int(env[i:i + 2], 16) for i in (1, 3, 5)], float)
        if m.get("metal"):  # a metal tints what it reflects: highlights and the environment take its colour
            spec_col, env_col = base * 1.15, envc * base / 255.0 * 1.2
        else:
            spec_col, env_col = np.full_like(base, 255.0), np.broadcast_to(envc, base.shape)
        col = base * (ambient + diffuse)[..., None] + spec_col * spec[..., None] + env_col * (fres + rim)[..., None]
        if m.get("emissive"):
            col = col + base * m["emissive"]
        return np.clip(col, 0, 255)

    # -- coordinates
    def norm(self, X, Y, Z):
        (x0, x1), (y0, y1), (z0, z1) = self.box
        P = np.stack([(np.asarray(X, float) - x0) / (x1 - x0), (np.asarray(Y, float) - y0) / (y1 - y0),
                      (np.asarray(Z, float) - z0) / (z1 - z0)], -1) - 0.5
        return P * self.aspect

    def proj_local(self, X, Y, Z):
        """Panel coordinates (pt) and depth (larger = nearer) of data points."""
        P = self.norm(X, Y, Z)
        return self.c[0] + self.s * (P @ self.R), self.c[1] - self.s * (P @ self.U), P @ self.D

    def proj(self, X, Y, Z):
        """Document coordinates (pt) and depth of data points."""
        sx, sy, d = self.proj_local(X, Y, Z)
        return sx + self.ox, sy + self.oy, d

    # -- surfaces
    def surface(self, X, Y, Z, colors=None, stops=None, zlim=None, light=(0.4, -0.5, 0.9), alpha=255, shade=0.55,
                smooth=(5, 3), two_sided=None, material=None):
        r"""An opaque (or ``alpha`` < 255: translucent) shaded surface on a grid. ``colors``: (n, m, 3) RGB, or an
        (n, m) grid of values coloured by ``stops`` over their range (a temperature, a phase…); else ``stops``
        (default ``sx.SEQ``) over ``zlim`` (default the box's z range). ``smooth``: lighting blur over
        (rows, cols), which hides banding along discontinuities; (1, 1) turns it off. ``two_sided=(front, back)``:
        each side its own colour (a hex or (n, m, 3) RGB; it replaces ``colors``), the front being the side
        $\partial_i P \times \partial_j P$ points to ($i$ the grid's first axis, $j$ its second): a Möbius band
        shows both on one sheet."""
        X, Y, Z = (np.asarray(a, float) for a in (X, Y, Z))
        zl = zlim or self.box[2]
        if colors is None and two_sided is None:
            colors = _d.cmap(Z, zl[0], zl[1], stops or _d.SEQ)
        elif colors is not None and np.ndim(colors) == 2:
            V = np.asarray(colors, float)
            if V.shape != X.shape:
                raise ValueError(f"colors: an (n, m) grid of values like X {X.shape}, or (n, m, 3) RGB; got {V.shape}")
            lo, hi = np.nanmin(V), np.nanmax(V)
            colors = _d.cmap(V, lo, hi if hi > lo else lo + 1, stops or _d.SEQ)
        P = self.norm(X, Y, Z)
        N = np.cross(np.gradient(P, axis=1), np.gradient(P, axis=0))
        N /= np.linalg.norm(N, axis=-1, keepdims=True) + 1e-12
        if two_sided is not None:
            def side(c):
                if isinstance(c, str):
                    return np.broadcast_to(np.array([int(c[i:i + 2], 16) for i in (1, 3, 5)], float), X.shape + (3,))
                return np.broadcast_to(np.asarray(c, float), X.shape + (3,))
            front = (N @ self.D) < 0  # N is ∂ⱼP × ∂ᵢP: the front (∂ᵢP × ∂ⱼP) faces the viewer where N points away
            colors = np.where(front[..., None], side(two_sided[0]), side(two_sided[1]))
        colors = np.asarray(colors, float)
        N *= np.where(N @ self.D < 0, -1.0, 1.0)[..., None]  # face the viewer
        if material is not None:  # camera-relative lights and a material (see lit)
            col = self.lit(N, np.broadcast_to(colors, X.shape + (3,)), material)
        else:
            L = np.array(light, float)
            L /= np.linalg.norm(L)
            lam = _box_blur(np.clip(N @ L, 0, 1), smooth)
            spec = _box_blur(np.clip(N @ ((L + self.D) / np.linalg.norm(L + self.D)), 0, 1) ** 24, smooth)
            col = np.clip(colors * ((1 - shade) + shade * lam)[..., None] + 255 * 0.18 * spec[..., None], 0, 255)
        sx, sy, d = self.proj_local(X, Y, Z)
        if alpha >= 255:
            self._opaque(*self._grid_arrays(sx, sy, d, col))
            return
        for p, z, c in self._grid_tris(sx, sy, d, col):
            self._tri(p, z, c, alpha)

    # ------------------------------------------------------------ solids
    def _solid(self, X, Y, Z, color, alpha=255, shade=0.55, smooth=(1, 1), material=None):
        rgb = np.array([int(color[i:i + 2], 16) for i in (1, 3, 5)], float)
        self.surface(X, Y, Z, colors=np.broadcast_to(rgb, X.shape + (3,)), alpha=alpha, shade=shade, smooth=smooth,
                     material=material)

    def sphere(self, center=(0, 0, 0), r=1.0, color="#3B5BDB", n=40, **kw):
        """A shaded sphere (data units; the box's aspect may make it an ellipsoid)."""
        u, v = np.meshgrid(np.linspace(0, 2 * np.pi, 2 * n), np.linspace(0, np.pi, n))
        cx, cy, cz = center
        self._solid(cx + r * np.cos(u) * np.sin(v), cy + r * np.sin(u) * np.sin(v), cz + r * np.cos(v), color, **kw)

    def torus(self, center=(0, 0, 0), R=1.0, r=0.35, color="#6B67EE", n=48, **kw):
        """A shaded torus about the z axis through ``center``: tube radius ``r`` around a circle of radius ``R``."""
        u, v = np.meshgrid(np.linspace(0, 2 * np.pi, 2 * n), np.linspace(0, 2 * np.pi, n))
        cx, cy, cz = center
        self._solid(cx + (R + r * np.cos(v)) * np.cos(u), cy + (R + r * np.cos(v)) * np.sin(u), cz + r * np.sin(v),
                    color, **kw)

    def cylinder(self, center=(0, 0, 0), r=0.5, h=1.0, color="#0500B5", n=48, caps=True, top_r=None, **kw):
        """A shaded upright cylinder (``top_r``: another top radius, 0 for a cone) standing on ``center``, ``h``
        high, closed by its caps."""
        top_r = r if top_r is None else top_r
        u, t = np.meshgrid(np.linspace(0, 2 * np.pi, n), np.linspace(0, 1, 8))
        rr = r + (top_r - r) * t
        cx, cy, cz = center
        self._solid(cx + rr * np.cos(u), cy + rr * np.sin(u), cz + h * t, color, **kw)
        if caps:
            for z, rad in ((cz, r), (cz + h, top_r)):
                if rad > 0:
                    k = np.linspace(0, 1, 6)[:, None]
                    self._solid(cx + rad * k * np.cos(u[:6]), cy + rad * k * np.sin(u[:6]), np.full((6, n), z), color, **kw)

    def cone(self, center=(0, 0, 0), r=0.5, h=1.0, color="#7A3EB1", n=48, **kw):
        """A shaded upright cone standing on ``center``."""
        self.cylinder(center, r, h, color, n, top_r=0.0, **kw)

    def cuboid(self, center=(0, 0, 0), size=(1, 1, 1), color="#5D9CEC", **kw):
        """A shaded box centred at ``center`` with sides ``size`` (a number: a cube)."""
        sz = np.broadcast_to(np.asarray(size, float), (3,)) / 2
        c = np.asarray(center, float)
        g = np.linspace(-1, 1, 2)
        A, B = np.meshgrid(g, g)
        one = np.ones_like(A)
        for axis in range(3):
            for side in (-1, 1):
                pts = [None, None, None]
                others = [k for k in range(3) if k != axis]
                pts[axis] = side * one
                pts[others[0]], pts[others[1]] = A, B
                self._solid(*(c[k] + sz[k] * pts[k] for k in range(3)), color, **kw)

    def translucent(self, patches, alpha=0.78, light=(0.3, -0.4, 0.9), shade=0.45):
        """Several surfaces drawn as one translucent object: all triangles sorted back to front and alpha-blended,
        both sides shaded. ``patches = [(X, Y, Z, colors[, alpha])]``. Doesn't write the z-buffer."""
        tris = []
        L = np.array(light, float)
        L /= np.linalg.norm(L)
        for patch in patches:
            X, Y, Z, colors = (np.asarray(a, float) for a in patch[:4])
            pa = patch[4] if len(patch) > 4 else alpha
            P = self.norm(X, Y, Z)
            N = np.cross(np.gradient(P, axis=1), np.gradient(P, axis=0))
            N /= np.linalg.norm(N, axis=-1, keepdims=True) + 1e-12
            col = np.clip(colors * ((1 - shade) + shade * np.abs(N @ L))[..., None], 0, 255)
            sx, sy, d = self.proj_local(X, Y, Z)
            tris += [(sum(z) / 3, p, c, pa) for p, z, c in self._grid_tris(sx, sy, d, col)]
        tris.sort(key=lambda t: t[0])
        for _, p, c, a in tris:
            hit = self._cover(p)
            if hit is None:
                continue
            sl, ins, (w0, w1, w2) = hit
            self._blend(sl, ins, w0[..., None] * c[0] + w1[..., None] * c[1] + w2[..., None] * c[2], a)

    def _grid_tris(self, sx, sy, d, col):
        r = self.res
        n, m = sx.shape
        for i in range(n - 1):
            for j in range(m - 1):
                for tri in (((i, j), (i + 1, j), (i + 1, j + 1)), ((i, j), (i + 1, j + 1), (i, j + 1))):
                    yield [(sx[a] * r, sy[a] * r) for a in tri], [d[a] for a in tri], [col[a] for a in tri]

    def _grid_arrays(self, sx, sy, d, col):
        """The grid's triangles, in :meth:`_grid_tris`'s order, as arrays: pixel x and y (T, 3), depths (T, 3) and
        colours (T, 3, 3)."""
        n, m = sx.shape
        f = (np.arange(n - 1)[:, None] * m + np.arange(m - 1)[None, :]).ravel()
        a, b, c, e = f, f + m, f + m + 1, f + 1
        tris = np.stack([np.stack([a, b, c], -1), np.stack([a, c, e], -1)], 1).reshape(-1, 3)
        r = self.res
        return (np.ravel(sx)[tris] * r, np.ravel(sy)[tris] * r, np.ravel(d)[tris],
                np.asarray(col, float).reshape(-1, 3)[tris])

    # candidate pixels rasterized at once (bounds the memory a frame takes)
    _CHUNK = 1 << 20
    # from this many triangles on, the native rasteriser draws them (starting it costs a few ms once)
    _NATIVE_MIN = 256

    def _opaque(self, X, Y, Z, C):
        """Opaque triangles into the z-buffer, all at once: the same pixels and colours as :meth:`_tri` one by one
        (the nearest wins; on a tie, the first drawn). Many triangles go to the native rasteriser (the same
        pixels, many times faster); numpy draws them when it isn't available."""
        if len(X) >= self._NATIVE_MIN:
            from .. import native
            if native.rasterize(self.img, self.zb, X, Y, Z, C, fresh=not self.img[..., 3].any()):
                return
        h, w = self.zb.shape
        lo_x, hi_x = np.floor(X.min(1)), np.ceil(X.max(1))
        lo_y, hi_y = np.floor(Y.min(1)), np.ceil(Y.max(1))
        x0, x1, x2 = X.T
        y0, y1, y2 = Y.T
        den = (y1 - y2) * (x0 - x2) + (x2 - x1) * (y0 - y2)
        ok = np.isfinite(den) & np.isfinite(Z).all(1) & (np.abs(den) >= 1e-9)
        ok &= (hi_x >= 0) & (lo_x <= w - 1) & (hi_y >= 0) & (lo_y <= h - 1)
        ids = np.flatnonzero(ok)
        if not len(ids):
            return
        xmin = np.maximum(0, lo_x[ids]).astype(np.int64)
        xmax = np.minimum(w - 1, hi_x[ids]).astype(np.int64)
        ymin = np.maximum(0, lo_y[ids]).astype(np.int64)
        ymax = np.minimum(h - 1, hi_y[ids]).astype(np.int64)
        bw = xmax - xmin + 1
        cnt = bw * (ymax - ymin + 1)
        zb, img = self.zb.reshape(-1), self.img.reshape(-1, 4)
        ends = np.cumsum(cnt)
        offs = ends - cnt
        start = 0
        while start < len(ids):
            stop = max(start + 1, int(np.searchsorted(ends, offs[start] + self._CHUNK, "right")))
            k = np.arange(start, stop)
            t = np.repeat(k, cnt[k])
            local = np.arange(len(t)) - np.repeat(offs[k] - offs[start], cnt[k])
            px = xmin[t] + local % bw[t]
            py = ymin[t] + local // bw[t]
            tt = ids[t]
            xs, ys = px + 0.5, py + 0.5
            dd = den[tt]
            w0 = ((y1 - y2)[tt] * (xs - x2[tt]) + (x2 - x1)[tt] * (ys - y2[tt])) / dd
            w1 = ((y2 - y0)[tt] * (xs - x2[tt]) + (x0 - x2)[tt] * (ys - y2[tt])) / dd
            w2 = 1 - w0 - w1
            inside = (w0 >= -1e-6) & (w1 >= -1e-6) & (w2 >= -1e-6)
            tt, px, py, w0, w1, w2 = tt[inside], px[inside], py[inside], w0[inside], w1[inside], w2[inside]
            zz = w0 * Z[tt, 0] + w1 * Z[tt, 1] + w2 * Z[tt, 2]
            pix = py * w + px
            # per pixel: the nearest, the first drawn among equals
            order = np.lexsort((tt, -zz, pix))
            ps = pix[order]
            first = order[np.r_[True, ps[1:] != ps[:-1]]] if len(ps) else order
            sel = first[zz[first] > zb[pix[first]]]
            zb[pix[sel]] = zz[sel]
            ts = tt[sel]
            cc = w0[sel, None] * C[ts, 0] + w1[sel, None] * C[ts, 1] + w2[sel, None] * C[ts, 2]
            img[pix[sel], :3] = cc.astype(np.uint8)
            img[pix[sel], 3] = 255
            start = stop

    def _cover(self, p):
        """Pixels inside triangle p (z-buffer pixel coords): (slices, inside mask, barycentric weights) or None."""
        (x0, y0), (x1, y1), (x2, y2) = p
        xmin, xmax = int(max(0, np.floor(min(x0, x1, x2)))), int(min(self.img.shape[1] - 1, np.ceil(max(x0, x1, x2))))
        ymin, ymax = int(max(0, np.floor(min(y0, y1, y2)))), int(min(self.img.shape[0] - 1, np.ceil(max(y0, y1, y2))))
        if xmin > xmax or ymin > ymax:
            return None
        den = (y1 - y2) * (x0 - x2) + (x2 - x1) * (y0 - y2)
        if abs(den) < 1e-9:
            return None
        xs, ys = np.meshgrid(np.arange(xmin, xmax + 1) + 0.5, np.arange(ymin, ymax + 1) + 0.5)
        w0 = ((y1 - y2) * (xs - x2) + (x2 - x1) * (ys - y2)) / den
        w1 = ((y2 - y0) * (xs - x2) + (x0 - x2) * (ys - y2)) / den
        w2 = 1 - w0 - w1
        inside = (w0 >= -1e-6) & (w1 >= -1e-6) & (w2 >= -1e-6)
        if not inside.any():
            return None
        return (slice(ymin, ymax + 1), slice(xmin, xmax + 1)), inside, (w0, w1, w2)

    def _blend(self, sl, mask, cc, a):
        im = self.img[sl]
        old = im[mask].astype(float)
        oa = old[:, 3:4] / 255.0
        out_a = a + oa * (1 - a)
        rgb = (cc[mask] * a + old[:, :3] * oa * (1 - a)) / np.maximum(out_a, 1e-6)
        im[mask, :3] = np.clip(rgb, 0, 255).astype(np.uint8)
        im[mask, 3] = (out_a[:, 0] * 255).astype(np.uint8)

    def _tri(self, p, z, c, alpha):
        hit = self._cover(p)
        if hit is None:
            return
        sl, inside, (w0, w1, w2) = hit
        zz = w0 * z[0] + w1 * z[1] + w2 * z[2]
        sub = self.zb[sl]
        upd = inside & (zz > sub)
        if not upd.any():
            return
        cc = w0[..., None] * c[0] + w1[..., None] * c[1] + w2[..., None] * c[2]
        if alpha >= 255:
            sub[upd] = zz[upd]
            im = self.img[sl]
            im[upd, :3] = cc[upd].astype(np.uint8)
            im[upd, 3] = 255
        else:  # a translucent sheet blends over what's behind it and keeps the opaque surface's depth
            self._blend(sl, upd, cc, alpha / 255.0)

    # -- vector overlays
    def visible(self, X, Y, Z, eps=0.012):
        """For each data point: is it in front of every surface drawn so far (within ``eps``, in box units)?"""
        sx, sy, d = self.proj_local(np.atleast_1d(X), np.atleast_1d(Y), np.atleast_1d(Z))
        r = self.res
        h, w = self.zb.shape
        ix = np.clip((sx * r).astype(int), 0, w - 1)
        iy = np.clip((sy * r).astype(int), 0, h - 1)
        zmax = np.full(len(ix), -np.inf)
        for di in (-1, 0, 1):  # nothing in the small neighbourhood clearly in front
            for dj in (-1, 0, 1):
                zmax = np.maximum(zmax, self.zb[np.clip(iy + di, 0, h - 1), np.clip(ix + dj, 0, w - 1)])
        return d >= zmax - eps

    def visible_runs(self, X, Y, Z, eps=0.012):
        """The visible pieces of a curve, as (k, 2) arrays in document coordinates."""
        X, Y, Z = (np.asarray(a, float) for a in (X, Y, Z))
        vis = self.visible(X, Y, Z, eps)
        sx, sy, _ = self.proj(X, Y, Z)
        runs, start = [], None
        for k, v in enumerate(np.r_[vis, False]):
            if v and start is None:
                start = k
            elif not v and start is not None:
                if k - start > 1:
                    runs.append(np.c_[sx[start:k], sy[start:k]])
                start = None
        return runs

    def lines(self, curves, col=None, w=0.5, dash=None, hidden=True, eps=0.012):
        """Curves ``[(xs, ys, zs), …]`` drawn where visible (everywhere if ``hidden=False``)."""
        curves = [[np.atleast_1d(np.asarray(a, float)) for a in c] for c in curves]
        if not curves:
            return None
        X, Y, Z = (np.concatenate([c[k] for c in curves]) for k in range(3))   # one visibility pass for them all
        sx, sy, _ = self.proj(X, Y, Z)
        vis = self.visible(X, Y, Z, eps) if hidden else np.ones(len(X), bool)
        segs, at = [], 0
        for c in curves:
            m = len(c[0])
            v = np.r_[False, vis[at:at + m], False]
            edges = np.flatnonzero(np.diff(v.astype(np.int8)))
            for a, b in zip(edges[::2], edges[1::2]):
                if b - a > 1:
                    segs.append(np.c_[sx[at + a:at + b], sy[at + a:at + b]])
            at += m
        if segs:
            return _d.multi(segs, stroke=col or _d.INK, width=w, dash=dash, fill=None)
        return None

    def dots(self, xs, ys, zs, r=1.6, col=None, hidden=True, eps=0.012):
        """Points, the hidden ones left out."""
        xs, ys, zs = (np.atleast_1d(np.asarray(a, float)) for a in (xs, ys, zs))
        keep = self.visible(xs, ys, zs, eps) if hidden else np.ones(len(xs), bool)
        sx, sy, _ = self.proj(xs[keep], ys[keep], zs[keep])
        _d.dots(np.c_[sx, sy], r, col or _d.INK)

    def mesh(self, X, Y, Z, every=(4, 4), col="#FFFFFF", w=0.35, dense=6, jump=0.18):
        """Grid lines of a surface (every k-th row / column), sampled ``dense`` times finer for clean clipping.
        Lines are cut where z jumps by more than ``jump`` times the box's z range (a shock wall)."""
        X, Y, Z = (np.asarray(a, float) for a in (X, Y, Z))
        n, m = Z.shape
        dz = jump * (self.box[2][1] - self.box[2][0])

        def dens(a, b, c):
            t = np.linspace(0, len(a) - 1, (len(a) - 1) * dense + 1)
            k = np.arange(len(a))
            return np.interp(t, k, a), np.interp(t, k, b), np.interp(t, k, c)

        def split(a, b, c):
            out, s0 = [], 0
            for k in list(np.where(np.abs(np.diff(c)) > dz)[0]) + [len(a) - 1]:
                if k + 1 - s0 > 1:
                    out.append(dens(a[s0:k + 1], b[s0:k + 1], c[s0:k + 1]))
                s0 = k + 1
            return out

        curves = []
        for i in range(0, n, every[0]):
            curves += split(X[i], Y[i], Z[i])
        for j in range(0, m, every[1]):
            curves += split(X[:, j], Y[:, j], Z[:, j])
        return self.lines(curves, col, w)

    def _back(self):
        (x0, x1), (y0, y1), _ = self.box
        return (x0 if self.D[0] > 0 else x1), (y0 if self.D[1] > 0 else y1)

    def floor(self, col=None, w=0.5, grid=4):
        """The three back faces of the box as hairlines, with a floor grid of ``grid`` by ``grid`` cells; draw it before
        :meth:`place`."""
        (x0, x1), (y0, y1), (z0, z1) = self.box
        bx, by = self._back()
        edges = [((x0, by, z0), (x1, by, z0)), ((bx, y0, z0), (bx, y1, z0)), ((bx, by, z0), (bx, by, z1)),
                 ((x0, by, z1), (x1, by, z1)), ((bx, y0, z1), (bx, y1, z1)), ((x0, by, z0), (x0, by, z1)),
                 ((x1, by, z0), (x1, by, z1)), ((bx, y0, z0), (bx, y0, z1)), ((bx, y1, z0), (bx, y1, z1))]
        for t in np.linspace(0, 1, grid + 2)[1:-1]:
            xx, yy = x0 + t * (x1 - x0), y0 + t * (y1 - y0)
            edges += [((xx, y0, z0), (xx, y1, z0)), ((x0, yy, z0), (x1, yy, z0))]
        segs = []
        for a, b in edges:
            sx, sy, _ = self.proj(*(np.array([a[i], b[i]]) for i in range(3)))
            segs.append(np.c_[sx, sy])
        return _d.multi(segs, stroke=col or _d.HAIR, width=w, fill=None)

    def seen(self, x, y, z, radius: float = 4.0) -> float:
        """How much of the point (x, y, z) is in view, from 0 to 1: the share of nine samples round it (``radius`` pt) not
        hidden behind what is rasterized so far. Smooth as the point slips behind a surface, for fading labels."""
        sx, sy, d = self.proj_local(np.array([x]), np.array([y]), np.array([z]))
        h, w = self.zb.shape
        if not (0 <= sx[0] < self.W and 0 <= sy[0] < self.H):
            return 0.0
        ang = np.linspace(0, 2 * np.pi, 8, endpoint=False)
        px = np.r_[sx[0], sx[0] + radius * np.cos(ang)] * self.res
        py = np.r_[sy[0], sy[0] + radius * np.sin(ang)] * self.res
        ix, iy = np.clip(px.astype(int), 0, w - 1), np.clip(py.astype(int), 0, h - 1)
        # visible where nothing nearer than the point (beyond a small tolerance) is drawn there
        tol = 0.012 + 0.002 * radius
        return float(np.mean(self.zb[iy, ix] <= d[0] + tol))

    def callout(self, text, at, side=None, dist: float = 36.0, size: float = 11.0, col=None, line=None,
                tex: bool = False, fade: bool = True, dot: bool = True, glow: bool = False, avoid: bool = True,
                opacity: float = 100.0):
        """A label pinned to the 3D point ``at`` by a leader line: it follows the point as the camera moves, fades
        as the point slips behind a surface (``fade``; see :meth:`seen`) and keeps clear of the scene's other
        callouts (``avoid``). ``side``: (dx, dy) the direction to put it in (default: away from the panel's
        centre, so it doesn't jump as the view turns), ``dist`` pt along it. ``tex``: LaTeX instead of plain text.
        Draw after :meth:`place` (it reads the depth buffer). Returns the label's box, or None when hidden."""
        x, y, z = map(float, at)
        k = self.seen(x, y, z) if fade else 1.0
        k = float(np.clip((k - 0.15) / 0.7, 0.0, 1.0))
        if k <= 0.01:
            return None
        op = opacity * k
        px, py, _ = self.proj(np.array([x]), np.array([y]), np.array([z]))
        p = np.array([px[0], py[0]])
        c = np.array([self.ox + self.W / 2, self.oy + self.H / 2])
        u = np.asarray(side, float) if side is not None else (p - c)
        u = u / (np.linalg.norm(u) or 1.0)
        if np.linalg.norm(u) == 0:
            u = np.array([1.0, 0.0])
        col = col or _d.INK
        width = (0.56 * size * len(str(text)) if tex else _d.textbox(str(text), size)["w"]) + 6
        height = 1.3 * size
        placed = getattr(self, "_callouts", [])

        def box_at(q):
            left = q[0] if u[0] >= 0 else q[0] - width
            return (left, q[1] - height * 0.75, left + width, q[1] + height * 0.35)

        def clash(b):
            return any(not (b[2] < o[0] or o[2] < b[0] or b[3] < o[1] or o[3] < b[1]) for o in placed)

        q = p + u * dist
        if avoid:   # slide further out (then round a little) until clear of the others
            for step in range(12):
                cand = p + u * (dist + 12 * step)
                if not clash(box_at(cand)):
                    q = cand
                    break
                turn = 0.35 * (1 if step % 2 else -1) * (step // 2 + 1)
                r = np.array([[np.cos(turn), -np.sin(turn)], [np.sin(turn), np.cos(turn)]])
                cand = p + (r @ u) * (dist + 6 * step)
                if not clash(box_at(cand)):
                    q = cand
                    break
        b = box_at(q)
        placed.append(b)
        self._callouts = placed
        elbow = q - np.array([4.0 if u[0] >= 0 else -4.0, 0.0])
        _d.poly(np.array([p, elbow]), stroke=line or col, width=0.9, fill=None, opacity=op)   # the leader
        if dot:
            _d.circle(*p, 2.4, fill=line or col, stroke=None, opacity=op,
                      glow={"color": line or col, "size": 6} if glow else None)
        anchor = "left" if u[0] >= 0 else "right"
        tx = q[0] + (2 if u[0] >= 0 else -2)
        if tex:   # LaTeX has no opacity: it shows once the point is mostly in view
            if op >= 50:
                _d.tex(str(text), tx, q[1] + 0.35 * size, size, col, anchor)
        else:
            _d.text(str(text), tx, q[1] + 0.35 * size, size, col, anchor=anchor, opacity=op if op < 100 else None)
        return b

    def label(self, s, x, y, z, size=7, col=None, anchor="center", dx=0, dy=0):
        """A LaTeX label at a data point (shifted by dx, dy pt)."""
        sx, sy, _ = self.proj(np.array([x]), np.array([y]), np.array([z]))
        return _d.tex(s, float(sx[0]) + dx, float(sy[0]) + dy, size, col or _d.INK, anchor)

    def axes_labels(self, xl, yl, zl, size=7.5, col=None, gap=4.0):
        """Axis names beside the front floor edges, pushed outward from the box ``gap`` pt clear of the edge, and at
        the top of the back vertical edge. An axis seen end-on, or an empty name, gets none."""
        (x0, x1), (y0, y1), (z0, z1) = self.box
        bx, by = self._back()
        fx, fy = x0 + x1 - bx, y0 + y1 - by
        col = col or _d.MUTED
        cx, cy, _ = self.proj((x0 + x1) / 2, (y0 + y1) / 2, z0)

        def side(s, a, b):
            sx, sy, _ = self.proj(*(np.array([a[i], b[i]]) for i in range(3)))
            if not s or np.hypot(sx[1] - sx[0], sy[1] - sy[0]) < size:
                return
            mx, my = (sx[0] + sx[1]) / 2, (sy[0] + sy[1]) / 2
            ex, ey = sx[1] - sx[0], sy[1] - sy[0]
            nx, ny = -ey, ex  # normal of the edge, turned away from the floor's centre
            if nx * (mx - cx) + ny * (my - cy) < 0:
                nx, ny = -nx, -ny
            L = np.hypot(nx, ny)
            nx, ny = nx / L, ny / L
            b = _d.texbox(s, size)
            off = gap + abs(nx) * b["w"] / 2 + abs(ny) * b["h"] / 2
            _d.tex(s, float(mx + nx * off), float(my + ny * off), size, col, "center", valign="middle")

        side(xl, (x0, fy, z0), (x1, fy, z0))
        side(yl, (fx, y0, z0), (fx, y1, z0))
        if zl:
            self.label(zl, bx, by, z1, size, col, dy=-5)

    # -- axes
    def axes(self, step=None, origin=(0.0, 0.0, 0.0), ticks=None, numbers=True, labels=("$x$", "$y$", "$z$"),
             planes=(), tips=True, color=None, width=0.7, size=6.0, tick=3.0, fmt="{:g}", backing=None, **kw) -> int:
        """Axes through ``origin``, drawn after :meth:`place`: axis lines with cone tips, tick marks
        every ``step`` (one or per axis; default the steps of :func:`~splinx.three.axes3d.ThreeDAxes`, else 1) or
        at ``ticks`` (``{"x": [...]}`` / three lists), numbers (``fmt``: format string or a function from value to label; the origin's
        left out unless ``exclude_origin=False``), axis names at the tips, grid lines on ``planes`` ("xy",
        ("xy", "xz") or ``{"xy": level}``). Lines are cut where hidden; numbers and names are upright billboards,
        left out when their point is hidden, drawn far to near (``backing``: a plate colour behind each). Sizes in
        pt (``size``, ``tick``, ``tip``, ``tip_width``, ``gap``, ``label_size``); ``grid_color``, ``grid_width``;
        ``text(s, x, y, size, col)``: another label function (centred at x, y; e.g. a plain font). Returns the
        number of shapes."""
        from .axes3d import axes
        return axes(self, step, origin, ticks, numbers, labels, planes, tips, color, width, size, tick, fmt=fmt,
                    backing=backing, **kw)

    # -- 3D arrows
    def arrow(self, start, end, color="#1EAAF3", width=1.6, tip=7.0, tip_width=5.0, render="image", **kw):
        """One 3D arrow from ``start`` to ``end`` (data units): a round shaft and a cone tip, shaded. Sizes in pt;
        ``render="image"`` (z-buffered, before :meth:`place`) or ``"vector"`` (after it). See :meth:`arrows`."""
        from .arrows import arrows
        return arrows(self, [start], [end], color=color, width=width, tip=tip, tip_width=tip_width, render=render, **kw)

    def arrows(self, starts, ends=None, vectors=None, color="#1EAAF3", width=1.6, tip=7.0, tip_width=5.0,
               render="image", n=16, hidden=True, eps=0.012, stroke=None):
        """Many 3D arrows at once, ``starts`` (n, 3) to ``ends`` or along ``vectors``; ``color``: one or one per
        arrow. ``render="image"``: triangles in the z-buffer (exact occlusion; before :meth:`place`);
        ``"vector"``: projected silhouettes drawn far to near (after it). See :mod:`splinx.three.arrows`."""
        from .arrows import arrows
        return arrows(self, starts, ends, vectors, color, width, tip, tip_width, render, n, hidden, eps, stroke)

    def field(self, f, n=5, scale=None, stops=None, color=None, **kw):
        r"""Arrows of a 3D vector field ``f(X, Y, Z)`` returning ``(U, V, W)`` on an $n \times n \times n$ grid in the box, centred on the
        grid points and coloured by length (``stops``) unless ``color``; returns the scale (data per field unit)."""
        from .arrows import field
        return field(self, f, n, scale, stops, color, **kw)

    # -- Gaussian splats
    def project_splats(self, means3d, covs3d):
        r"""Project 3D splats to the page, mapping means (n, 3) and covariances (n, 3, 3) to 2D ones and depths.

        Inputs are in data units (covariances may also be a sigma, or (n,) sigmas). Returns document means (n, 2),
        panel covariances (n, 2, 2) in $\mathrm{pt}^2$ and depths (n,), larger = nearer. The projection is linear,
        so $\Sigma_2 = J \Sigma_3 J^{\top}$ with $J = s \begin{bmatrix} R \\ -U \end{bmatrix}
        \operatorname{diag}(\mathrm{aspect} / \mathrm{box\ size})$ (the $2 \times 3$ map from data to pt) is exact."""
        m = np.atleast_2d(np.asarray(means3d, float))
        n = len(m)
        c = np.asarray(covs3d, float)
        if c.ndim == 0 or (c.ndim == 1 and len(c) == n):
            c = np.broadcast_to(c, (n,))[:, None, None] ** 2 * np.eye(3)
        elif c.shape == (3, 3):
            c = np.broadcast_to(c, (n, 3, 3))
        sx, sy, d = self.proj(m[:, 0], m[:, 1], m[:, 2])
        size = np.array([b[1] - b[0] for b in self.box], float)
        J = self.s * np.stack([self.R, -self.U]) * (self.aspect / size)[None, :]
        return np.c_[sx, sy], J @ c @ J.T, d

    def splats(self, means3d, covs3d, colors, opacity=0.8, style="contours", hidden=True, eps=0.012, **kw):
        """3D Gaussian splats: projected (:meth:`project_splats`), sorted far to near and drawn by
        :func:`splinx.splats.splats` (``levels``, ``extent``, ``outline``, ``res`` … pass through).

        ``style="soft"`` composites them into a raster on the z-buffer's pixel grid and skips the pixels behind a
        surface drawn so far (a splat's depth is its mean's); call it after :meth:`place`. ``style="contours"``
        stays vector: with ``hidden``, splats whose mean is behind a surface are left out, the rest are not cut."""
        from . import gaussians as _sp

        xy, cov, d = self.project_splats(means3d, covs3d)
        n = len(xy)
        col = _sp._rgb(colors, n)
        op = np.broadcast_to(np.asarray(opacity, float), (n,))
        keep = np.ones(n, bool)
        if hidden and style != "soft":
            m = np.atleast_2d(np.asarray(means3d, float))
            keep = self.visible(m[:, 0], m[:, 1], m[:, 2], eps)
        idx = np.where(keep)[0]
        idx = idx[np.argsort(d[idx], kind="stable")]  # far first
        if style != "soft":
            return _sp.splats(xy, cov, col, op, style=style, order=idx, **kw)
        extent, res = kw.get("extent", 3.0), self.res
        box = (self.ox, self.oy, self.ox + self.zb.shape[1] / res, self.oy + self.zb.shape[0] / res)
        rgba, box = _sp.rasterize(xy, cov, col, op, extent, res, idx, box=box, depth=d,
                                  zbuf=self.zb if hidden else None, eps=eps)
        return _sp._place(rgba, box, kw.get("name", "splats"))

    def ambient_occlusion(self, radius: float = 10.0, reach: float = 0.15, strength: float = 0.7):
        """Darken creases, hollows and the places where objects meet, from the depth buffer: each pixel by how much
        of what lies within ``radius`` pt around it is nearer, up to ``reach`` (box units) nearer. ``strength``
        from 0 to 1. Call it after the surfaces and before :meth:`place` (and before :meth:`depth_of_field`)."""
        from .. import native
        native.ambient_occlusion(self.img, self.zb, float(radius) * self.res, float(reach), float(strength))

    def floor_shadow(self, V, F, z=None, light=(0.25, -0.2, 1.0), blur: float = 8.0, darkness: float = 0.55,
                     color="#000000"):
        """The shadow a triangle mesh (``V`` (n, 3) data points, ``F`` (m, 3)) casts on the floor plane at height
        ``z`` (default just under the mesh) along ``light`` (a direction towards the light), softened by ``blur``
        pt and ``darkness`` (0 to 1) deep: it darkens what is drawn so far (a floor) and fills empty pixels; draw the
        mesh after it."""
        from .. import native
        V = np.asarray(V, float)
        z = float(V[:, 2].min()) if z is None else float(z)
        L = np.asarray(light, float)
        if abs(L[2]) < 1e-6:
            raise ValueError("floor_shadow: the light must come from above (light[2] > 0)")
        t = (V[:, 2] - z) / L[2]
        P = V - t[:, None] * L          # every point slid along the light onto the plane
        P[:, 2] = z
        sx, sy, d = self.proj_local(P[:, 0], P[:, 1], P[:, 2])
        h, w = self.zb.shape
        mask = np.zeros((h, w, 4), np.uint8)
        mz = np.full((h, w), -np.inf)
        F = np.asarray(F)
        X, Y = sx[F] * self.res, sy[F] * self.res
        if not native.rasterize(mask, mz, X, Y, d[F], np.full(F.shape + (3,), 255.0), fresh=True):
            tmp = Scene3D.__new__(Scene3D)
            tmp.img, tmp.zb, tmp.res = mask, mz, self.res
            Scene3D._opaque(tmp, X, Y, d[F], np.full(F.shape + (3,), 255.0))
        a = mask[..., 3].astype(float) / 255.0
        k = max(1, int(round(blur * self.res / 2)))
        a = _box_blur(_box_blur(a, (2 * k + 1, 2 * k + 1)), (2 * k + 1, 2 * k + 1)) * float(darkness)
        rgb = np.array([int(color[i:i + 2], 16) for i in (1, 3, 5)], float)
        empty = ~np.isfinite(self.zb)
        img = self.img.astype(float)
        # over what is already drawn (a floor): darkened; on empty pixels: a shadow of its own
        img[..., :3] = np.where(empty[..., None], rgb, img[..., :3] * (1 - a[..., None]) + rgb * a[..., None])
        img[..., 3] = np.where(empty, 255 * a, img[..., 3])
        self.img[...] = np.clip(np.round(img), 0, 255).astype(np.uint8)

    def depth_of_field(self, focus=None, blur: float = 6.0, depth_range: float = 0.5):
        """Blur what is rasterized so far by its distance from ``focus``, as a lens with a wide aperture would:
        ``focus`` a data point (x, y, z: the surface seen there is sharp) or a depth (default: what is seen at the
        panel's centre), ``blur`` the largest
        blur radius in pt, reached ``depth_range`` (box units, the box's drawn size being about 1) in front of or
        behind the focus; the background takes the full blur. Call it after the surfaces and before
        :meth:`place`; lines and labels drawn as vectors stay sharp."""
        from .. import native
        if focus is None:
            h, w = self.zb.shape
            c = self.zb[h // 2 - 2:h // 2 + 3, w // 2 - 2:w // 2 + 3]
            c = c[np.isfinite(c)]
            focus = float(np.median(c)) if c.size else float(np.nanmax(np.where(np.isfinite(self.zb), self.zb, np.nan)))
        elif np.ndim(focus) == 1 and len(focus) == 3:
            # the surface seen at that point (a ball's front, not its centre); its own depth where nothing is drawn
            x, y, d = self.proj_local(*focus)
            h, w = self.zb.shape
            ix, iy = int(np.clip(x * self.res, 0, w - 1)), int(np.clip(y * self.res, 0, h - 1))
            z = self.zb[iy, ix]
            focus = float(z) if np.isfinite(z) else float(d)
        native.depth_of_field(self.img, self.zb, float(focus), float(depth_range), float(blur) * self.res)
        return focus

    def place(self, name="surf"):
        """Place the rasterized surfaces as an image covering the panel."""
        _d.image(self.img, self.ox, self.oy, self.W, self.H, name)
