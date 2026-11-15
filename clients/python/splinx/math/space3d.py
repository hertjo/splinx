r"""Linear maps of space, shown as a lattice and the unit cube turning into a parallelepiped.

This module is the three-dimensional companion of :mod:`~splinx.math.linalg`. A $3 \times 3$ matrix acts on a
lattice of lines and on the unit cube, whose image is a parallelepiped filled sky for $\det M > 0$ and violet for
$\det M < 0$; the images of $\hat\imath$, $\hat\jmath$, $\hat k$ and the determinant are shown with it.
Everything is drawn as vector paths through an orthographic camera (no z-buffer image), so it stays crisp in
stills and PDFs.

    S = sm.LinearSpace3D(40, 20, 400, 240)            # a panel at (x, y, w, h)
    sx.add(S)
    sx.play(S.to([[1, 1, 0], [0, 1, 0], [0, 0, 1]]))  # along a 3×3 MatrixPath (polar when it must)
    sx.play(S.turn(az=30), duration=2)                 # move the camera
"""
from __future__ import annotations

import numpy as np

from .. import draw as _draw
from ..anim.timeline import Animation, Value
from ._glyphs import label as _label
from .linalg import MatrixTo, _as_numeric, _segments, vector
from .sampling import clip_segments
from .theme import T

__all__ = ["LinearSpace3D"]

# the unit cube's faces as corner indices (corner k = bits (x, y, z) of k)
_FACES = np.array([[0, 2, 6, 4], [1, 3, 7, 5], [0, 1, 5, 4], [2, 3, 7, 6], [0, 1, 3, 2], [4, 5, 7, 6]])
_CORNERS = np.array([[(k >> 0) & 1, (k >> 1) & 1, (k >> 2) & 1] for k in range(8)], float)


class LinearSpace3D:
    r"""Space under a 3×3 matrix, with a lattice, the image of the unit cube and the determinant, as a drawing function.

    In the panel (x, y, w, h) it draws a lattice of lines through the integer points of $[-n, n]^3$ (``n``; three
    paths, one per direction, clipped to the panel); the unit cube's image (back faces, then $\hat\imath$,
    $\hat\jmath$, $\hat k$ in sky, violet and lilac, then front faces; filled sky when $\det M > 0$, violet when
    $\det M < 0$); faint axes; and a ``det`` readout (True: top left, or a point). ``eigen=True`` makes the real
    eigenlines glow.

    ``M`` is a matrix (then ``S.to``, ``S.apply`` and ``S.reset`` animate it along a :class:`MatrixPath`), a Value or a
    function. The camera (azimuth and elevation in degrees, as :class:`~splinx.three.Camera`) is ``S.camera``, a
    Value ``[az, el]``: ``S.turn(az=…, el=…)`` moves it. ``scale`` is pt per unit (default: $[-n, n]^3$ fits the
    panel)."""

    def __init__(self, x, y, w, h, M=None, az: float = -55.0, el: float = 22.0, n: int = 2, scale=None,
                 mode: str = "auto", lattice: bool = True, cube: bool = True, basis: bool = True, det=True,
                 eigen: bool = False, axes: bool = True, size: float = 11.0, labels: bool = True):
        self.x, self.y, self.w, self.h = float(x), float(y), float(w), float(h)
        if M is None or not (hasattr(M, "numeric") or isinstance(M, Value) or callable(M)):
            self.value = Value(np.eye(3) if M is None else np.asarray(M, float))
            self.src = self.value
        else:
            self.value = M if isinstance(M, Value) else None
            self.src = M
        self.camera = Value([float(az), float(el)])
        self.n, self.mode = int(n), mode
        self.scale = float(scale) if scale else min(w, h) / (2.0 * self.n * 1.3)
        self.lattice, self.cube, self.basis, self.det, self.axes = lattice, cube, basis, det, axes
        self.eigen_level = Value(1.0 if eigen else 0.0)
        self.size, self.labels = size, labels
        g = np.arange(-self.n, self.n + 1, dtype=float)
        A, B = np.meshgrid(g, g, indexing="ij")
        self._grid = np.c_[A.ravel(), B.ravel()]
        self.__name__ = "LinearSpace3D"

    # -- state
    def matrix(self) -> np.ndarray:
        M = _as_numeric(self.src)
        if M.shape != (3, 3):
            out = np.eye(3)
            if M.ndim == 2:
                r, c = min(3, M.shape[0]), min(3, M.shape[1])
                out[:r, :c] = M[:r, :c]
            M = out
        return M

    def _val(self):
        if self.value is None:
            raise TypeError("this space follows a Matrix or a function: animate that instead")
        return self.value

    def to(self, M, mode: str | None = None, ease=None) -> Animation:
        return MatrixTo(self._val(), M, mode or self.mode, ease=ease)

    def apply(self, M, mode: str | None = None, ease=None) -> Animation:
        return MatrixTo(self._val(), M, mode or self.mode, compose=True, ease=ease)

    def reset(self, mode: str | None = None, ease=None) -> Animation:
        return self.to(np.eye(3), mode, ease)

    def turn(self, az: float | None = None, el: float | None = None, ease=None) -> Animation:
        """Move the camera to azimuth ``az`` / elevation ``el`` (degrees; None: as it is then)."""
        return _CamTo(self.camera, az, el, ease)

    def show_eigen(self, ease=None) -> Animation:
        return self.eigen_level.to(1.0, ease)

    def hide_eigen(self, ease=None) -> Animation:
        return self.eigen_level.to(0.0, ease)

    # -- projection
    def frame(self):
        """$(R, U, D)$: the screen right, screen up and towards-the-viewer directions of the camera now."""
        az, el = np.radians(np.asarray(self.camera(), float))
        D = np.array([np.cos(el) * np.cos(az), np.cos(el) * np.sin(az), np.sin(el)])
        R = np.cross([0.0, 0.0, 1.0], D)
        if np.linalg.norm(R) < 1e-9:
            R = np.array([-np.sin(az), np.cos(az), 0.0])
        R = R / np.linalg.norm(R)
        return R, np.cross(D, R), D

    def project(self, P3, frame=None):
        """Project points (…, 3) to (pt (…, 2), depth (…)); larger depth is nearer."""
        R, U, D = frame or self.frame()
        P3 = np.asarray(P3, float)
        cx, cy = self.x + self.w / 2, self.y + self.h / 2
        s = self.scale
        return np.stack([cx + s * (P3 @ R), cy - s * (P3 @ U)], -1), P3 @ D

    # -- drawing
    def _clip(self, A, B):
        box = (self.x, self.y, self.x + self.w, self.y + self.h)
        keep, t0, t1 = clip_segments(A, B, box)
        d = B - A
        return np.stack([A + t0[:, None] * d, A + t1[:, None] * d], 1)[keep]

    def _draw_lattice(self, M, fr):
        t = T()
        n = self.n
        cols = (t.i, t.j, t.k)
        for ax in range(3):
            o = [k for k in range(3) if k != ax]
            P0 = np.zeros((len(self._grid), 3))
            P1 = np.zeros((len(self._grid), 3))
            P0[:, o], P1[:, o] = self._grid, self._grid
            P0[:, ax], P1[:, ax] = -n, n
            A, _ = self.project(P0 @ M.T, fr)
            B, _ = self.project(P1 @ M.T, fr)
            S = self._clip(A, B)
            from ..anim.morphs import lerp_color
            _segments(S, stroke=lerp_color(t.major, cols[ax], 0.25), width=0.6, fill=None, opacity=70)

    def _draw_axes(self, fr):
        t = T()
        n = self.n + 0.6
        E = np.eye(3) * n
        A, _ = self.project(-E, fr)
        B, _ = self.project(E, fr)
        _segments(np.stack([A, B], 1), stroke=t.ghost, width=0.8, fill=None, dash=[3, 3])

    def _faces(self, M, fr):
        C, depth = self.project(_CORNERS @ M.T, fr)
        R, U, D = fr
        d = float(np.linalg.det(M))
        out = []
        for f in _FACES:
            q = C[f]
            # facing the viewer or away: the outward normal (centre of the face minus the cube's centre) · D
            c3 = (_CORNERS[f] @ M.T).mean(0) - (np.full(3, 0.5) @ M.T)
            out.append((float(depth[f].mean()), q, float(c3 @ D) > 0))
        return out, d

    def _draw_faces(self, faces, d, front: bool):
        t = T()
        col = t.pos if d >= 0 else t.neg
        for z, q, facing in sorted(faces, key=lambda f: f[0]):
            if facing != front:
                continue
            if abs(d) > 1e-9:
                _draw.poly(q, True, fill=col, stroke=None, opacity=16 if front else 10)
            _draw.poly(q, True, fill=None, stroke=col, width=0.9 if front else 0.6, opacity=85 if front else 40)

    def _draw_basis(self, M, fr):
        t = T()
        O, _ = self.project(np.zeros(3), fr)
        for j, col, name in ((0, t.i, r"$\hat\imath$"), (1, t.j, r"$\hat\jmath$"), (2, t.k, r"$\hat k$")):
            tip, _ = self.project(M[:, j], fr)
            vector(O, tip, col, 2.0, 7.5)
            if self.labels:
                dv = tip - O
                L = float(np.hypot(*dv))
                if L > 10:
                    q = tip + dv / L * 9 + np.array([0, self.size * 0.35])
                    _label(name, float(q[0]), float(q[1]), self.size, col, anchor="center")

    def _draw_eigen(self, M, fr):
        lvl = float(self.eigen_level())
        if lvl <= 0.005:
            return
        t = T()
        w, V = np.linalg.eig(M)
        R = 6.0 * self.n
        for lam, v in zip(w, V.T):
            if abs(lam.imag) > 1e-9 or np.abs(v.imag).max() > 1e-9:
                continue
            v = np.real(v) / np.linalg.norm(np.real(v))
            A, _ = self.project(-R * v, fr)
            B, _ = self.project(R * v, fr)
            S = self._clip(A[None], B[None])
            col = t.pos if lam.real >= 0 else t.neg
            _segments(S, stroke=col, width=6.0, fill=None, opacity=16 * lvl)
            _segments(S, stroke=col, width=1.3, fill=None, opacity=90 * lvl)

    def _draw_det(self, d):
        if not self.det:
            return
        from ..anim.timeline import decimal
        t = T()
        x, y = (self.x + 8, self.y + 8 + self.size) if self.det is True else self.det
        decimal(d, x, y, self.size, digits=2, color=t.pos if d >= 0 else t.neg, prefix=r"$\det = $")

    def __call__(self):
        M = self.matrix()
        fr = self.frame()
        if self.axes:
            self._draw_axes(fr)
        if self.lattice:
            self._draw_lattice(M, fr)
        faces, d = self._faces(M, fr)
        if self.cube:
            self._draw_faces(faces, d, front=False)
        self._draw_eigen(M, fr)
        if self.basis:
            self._draw_basis(M, fr)
        if self.cube:
            self._draw_faces(faces, d, front=True)
        self._draw_det(float(np.linalg.det(M)))


class _CamTo(Animation):
    def __init__(self, v, az, el, ease=None):
        self.v, self.az, self.el, self.ease = v, az, el, ease

    @property
    def label(self):
        return "camera"

    def update(self, u):
        a = np.asarray(self.v._now, float)
        b = np.array([a[0] if self.az is None else self.az, a[1] if self.el is None else self.el], float)
        self.v._now = a + (b - a) * u

    def draw(self, u):
        pass
