r"""Moser's trick on the flat torus, computed by FFT and drawn as a grid of equal-area cells carried by the flow.

Moser's theorem says that two area forms with the same total area are related by a diffeomorphism, and its proof
builds that diffeomorphism as the flow of a time-dependent vector field. This module carries out the proof
numerically on the flat torus $T^2 = \mathbb{R}^2 / \mathbb{Z}^2$ and draws the result: equal squares are carried
to cells of equal mass for the new density. It is the computational counterpart of the flows in
:mod:`splinx.math.manifold.flows`.

The two area forms $\omega_0 = dx \wedge dy$ and $\omega_1 = f\, dx \wedge dy$ are joined by
$\omega_t = (1 - t)\,\omega_0 + t\,\omega_1$. With $d\tau = \omega_1 - \omega_0$ and the vector fields $X_t$
defined by $\iota_{X_t} \omega_t = -\tau$, the flow $\psi_t$ satisfies $\psi_t^* \omega_t = \omega_0$. Concretely

$$\tau = \partial_x \phi\, dy - \partial_y \phi\, dx, \qquad \Delta \phi = f - 1, \qquad
X_t = -\frac{\nabla \phi}{(1 - t) + t f},$$

with the Poisson equation solved by FFT.

    m = mf.MoserFlow(f, n=64)                 # f periodic on the unit square with mean 1 (rescaled if not)
    m.positions(P0, t)                        # the flow at time t of points (k, 2) (rk4, precomputed per point set)
    m.cell_masses(t, k=8)                     # masses of the images of a k by k grid of equal squares: all equal
    view = mf.MoserView(P, m, k=10); sx.add(view); sx.play(view.run(1))"""
from __future__ import annotations

import numpy as np

from ... import draw as _draw
from ...anim.timeline import Animation, Value
from ..theme import T

__all__ = ["MoserFlow", "MoserView"]


class MoserFlow:
    r"""Moser's isotopy on the flat torus for a given positive density.

    The density ``f`` is a function of $(x, y)$ arrays, periodic on $[0, 1)^2$ and positive; it is normalised to mean
    $1$. ``n`` is the size of the FFT grid and ``steps`` the number of Runge–Kutta steps from $t = 0$ to $t = 1$.

    ``X(x, y, t)`` is the Moser vector field $X_t$, ``positions(P0, t)`` the flow $\psi_t$, and ``density(x, y, t)``
    the density $(1 - t) + t f$ of $\omega_t$."""

    def __init__(self, f, n: int = 64, steps: int = 60):
        self.n, self.steps = int(n), int(steps)
        g = np.arange(n) / n
        X, Y = np.meshgrid(g, g, indexing="ij")
        F = np.asarray(f(X, Y), float) * np.ones_like(X)
        if F.min() <= 0:
            raise ValueError("MoserFlow: f must be positive")
        self.F = F / F.mean()
        self.f_raw = f
        self._scale = 1.0 / F.mean()
        k = np.fft.fftfreq(n, 1.0 / n) * 2 * np.pi
        KX, KY = np.meshgrid(k, k, indexing="ij")
        K2 = KX ** 2 + KY ** 2
        K2[0, 0] = 1.0
        rhs = np.fft.fft2(self.F - 1.0)
        phi_hat = -rhs / K2
        phi_hat[0, 0] = 0.0
        self.phi = np.real(np.fft.ifft2(phi_hat))
        self.gx = np.real(np.fft.ifft2(1j * KX * phi_hat))
        self.gy = np.real(np.fft.ifft2(1j * KY * phi_hat))
        self._cache: dict = {}

    def _interp(self, A, x, y):
        n = self.n
        fx, fy = np.mod(x, 1.0) * n, np.mod(y, 1.0) * n
        i, j = np.floor(fx).astype(int), np.floor(fy).astype(int)
        a, b = fx - i, fy - j
        i0, j0, i1, j1 = i % n, j % n, (i + 1) % n, (j + 1) % n
        return (A[i0, j0] * (1 - a) * (1 - b) + A[i1, j0] * a * (1 - b) + A[i0, j1] * (1 - a) * b + A[i1, j1] * a * b)

    def f(self, x, y):
        return np.asarray(self.f_raw(np.mod(x, 1.0), np.mod(y, 1.0)), float) * self._scale

    def density(self, x, y, t: float):
        return (1 - t) + t * self.f(x, y)

    def X(self, x, y, t: float):
        d = self.density(x, y, t)
        return -self._interp(self.gx, x, y) / d, -self._interp(self.gy, x, y) / d

    def paths(self, P0):
        r"""The flow of the points at every step, cached per point set.

        Returns $\psi_t(P_0)$ for $t = k / \mathit{steps}$, $k = 0, \dots, \mathit{steps}$, as an array
        $(\mathit{steps} + 1, m, 2)$."""
        P0 = np.asarray(P0, float).reshape(-1, 2)
        key = (P0.shape, P0.tobytes())
        if key not in self._cache:
            h = 1.0 / self.steps
            out = np.empty((self.steps + 1,) + P0.shape)
            Z = P0.copy()
            out[0] = Z
            for s in range(self.steps):
                t = s * h

                def V(Q, tt):
                    u, v = self.X(Q[:, 0], Q[:, 1], tt)
                    return np.c_[u, v]
                k1 = V(Z, t)
                k2 = V(Z + 0.5 * h * k1, t + 0.5 * h)
                k3 = V(Z + 0.5 * h * k2, t + 0.5 * h)
                k4 = V(Z + h * k3, t + h)
                Z = Z + h / 6 * (k1 + 2 * k2 + 2 * k3 + k4)
                out[s + 1] = Z
            self._cache[key] = out
        return self._cache[key]

    def positions(self, P0, t: float):
        A = self.paths(P0)
        s = float(np.clip(t, 0, 1)) * self.steps
        k = int(min(np.floor(s), self.steps - 1))
        u = s - k
        return A[k] + u * (A[k + 1] - A[k])

    def cell_masses(self, t: float = 1.0, k: int = 8, sub: int = 24, quad: int = 40):
        r"""The masses of the images of a grid of equal squares, which Moser's theorem says are all equal.

        For the $k \times k$ squares $Q$ of the grid, each of $\omega_0$-area $1/k^2$, it returns the
        $\omega_t$-masses $\int_{\psi_t(Q)} \omega_t$; Moser's theorem says they are all $1/k^2$. Each image cell is a
        polygon with ``sub`` points per side, integrated on a fine grid."""
        out = np.zeros((k, k))
        u = np.linspace(0, 1, sub + 1)[:-1]
        for i in range(k):
            for j in range(k):
                x0, y0, h = i / k, j / k, 1 / k
                edge = np.r_[np.c_[x0 + h * u, y0 + 0 * u], np.c_[x0 + h + 0 * u, y0 + h * u],
                             np.c_[x0 + h - h * u, y0 + h + 0 * u], np.c_[x0 + 0 * u, y0 + h - h * u]]
                poly = self.positions(edge, t)
                out[i, j] = _poly_mass(poly, lambda x, y: self.density(x, y, t), quad)
        return out


def _poly_mass(poly, dens, n):
    """Integrate a density over a simple polygon on a fine grid over its bounding box, masked by an even-odd test."""
    x0, y0 = poly.min(0)
    x1, y1 = poly.max(0)
    xs = x0 + (x1 - x0) * (np.arange(n) + 0.5) / n
    ys = y0 + (y1 - y0) * (np.arange(n) + 0.5) / n
    X, Y = np.meshgrid(xs, ys, indexing="ij")
    inside = np.zeros(X.shape, bool)
    px, py = poly[:, 0], poly[:, 1]
    qx, qy = np.roll(px, -1), np.roll(py, -1)
    for a, b, c, d in zip(px, py, qx, qy):
        cond = (b > Y) != (d > Y)
        with np.errstate(divide="ignore", invalid="ignore"):
            xin = a + (Y - b) * (c - a) / (d - b)
        inside ^= cond & (X < xin)
    return float((dens(X, Y) * inside).sum() * (x1 - x0) * (y1 - y0) / n / n)


class MoserView:
    r"""A drawing function for Moser's flow, with the density as a raster and a grid of equal squares carried along.

    It draws on the plot ``P`` (window $[0, 1]^2$) the density $f$ as a raster, and a $k \times k$ grid of equal
    $\omega_0$-squares carried by $\psi_t$ (``time``, a Value; :meth:`run`). The cells crowd where $f$ is large, and at
    $t = 1$ every image cell holds the same $\omega_1$-mass. ``tiles`` fills alternate cells as a checkerboard."""

    def __init__(self, P, flow: MoserFlow, k: int = 10, sub: int = 10, raster: int = 128, tiles: bool = True,
                 width: float = 0.8):
        self.P, self.flow, self.k, self.sub = P, flow, int(k), int(sub)
        self.time = Value(0.0)
        self.tiles, self.width = tiles, width
        g = (np.arange(raster) + 0.5) / raster
        X, Y = np.meshgrid(g, g, indexing="ij")
        self._F = flow.f(X, Y)
        self._img = None
        u = np.linspace(0, 1, sub + 1)
        lines = []
        for a in np.linspace(0, 1, k + 1):
            lines.append(np.c_[np.full_like(np.linspace(0, 1, k * sub + 1), a), np.linspace(0, 1, k * sub + 1)])
            lines.append(np.c_[np.linspace(0, 1, k * sub + 1), np.full_like(np.linspace(0, 1, k * sub + 1), a)])
        self._lines = lines
        self._L0 = np.concatenate(lines)
        cells = []
        for i in range(k):
            for j in range(k):
                if (i + j) % 2 == 0:
                    x0, y0, h = i / k, j / k, 1 / k
                    w = u[:-1]
                    cells.append(np.r_[np.c_[x0 + h * w, y0 + 0 * w], np.c_[x0 + h + 0 * w, y0 + h * w],
                                       np.c_[x0 + h - h * w, y0 + h + 0 * w], np.c_[x0 + 0 * w, y0 + h - h * w]])
        self._cells = cells
        self._C0 = np.concatenate(cells) if cells else np.zeros((0, 2))
        self.__name__ = "MoserView"

    def run(self, to: float = 1.0, ease="in_out") -> Animation:
        return self.time.to(float(to), ease)

    def _raster(self):
        if self._img is None:
            from ...anim.morphs import _rgb
            t = T()
            pos, bg = np.array(_rgb(t.pos)) * 255, np.array(_rgb(t.bg)) * 255
            a = np.clip((self._F - self._F.min()) / (np.ptp(self._F) + 1e-12), 0, 1).T[::-1][..., None] * 0.55
            img = np.zeros(a.shape[:2] + (4,), np.uint8)
            img[..., :3] = np.clip(bg * (1 - a) + pos * a, 0, 255)
            img[..., 3] = 255
            self._img = img
        return self._img

    def __call__(self):
        t = T()
        P = self.P
        x0, y0 = float(P.X(0)), float(P.Y(1))
        w, h = float(P.X(1)) - x0, float(P.Y(0)) - y0
        _draw.image(self._raster(), x0, y0, w, h, name="moser-density", smooth=True)
        s = float(self.time())
        box = (x0, y0, x0 + w, y0 + h)
        if self.tiles and len(self._C0):
            C = self.flow.positions(self._C0, s)
            per = 4 * self.sub
            polys = []
            for i in range(len(self._cells)):
                q = C[i * per:(i + 1) * per]
                # draw each cell in the copy of the torus that holds its centre
                c = q.mean(0)
                q = q - np.floor(c)
                polys.append(P.P(q[:, 0], q[:, 1]))
            _draw.multi(polys, True, fill=t.neg, stroke=None, opacity=30)
        L = self.flow.positions(self._L0, s)
        runs, start = [], 0
        for line in self._lines:
            seg = L[start:start + len(line)]
            start += len(line)
            seg = np.mod(seg, 1.0)
            jump = np.flatnonzero(np.abs(np.diff(seg, axis=0)).max(1) > 0.5) + 1
            for part in np.split(seg, jump):
                if len(part) > 1:
                    runs.append(P.P(part[:, 0], part[:, 1]))
        _draw.multi(runs, stroke=t.ink, width=self.width, fill=None)
        _draw.rect(x0, y0, w, h, fill=None, stroke=t.ink, width=1.0)
