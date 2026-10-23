"""Moser's trick on the flat torus T² = R²/Z²: two area forms ω₀ = dx∧dy and ω₁ = f dx∧dy with the same total
area are joined by ω_t = (1 − t)ω₀ + tω₁; with dτ = ω₁ − ω₀ and the vector fields X_t defined by ι_{X_t}ω_t = −τ,
the flow ψ_t satisfies ψ_t*ω_t = ω₀. Concretely τ = ∂ₓφ dy − ∂ᵧφ dx with Δφ = f − 1 (solved by FFT), and
X_t = −∇φ / ((1 − t) + t f).

    m = mf.MoserFlow(f, n=64)                 # f on [0, 1)² (periodic) with mean 1 (rescaled if not)
    m.positions(P0, t)                        # ψ_t of points (k, 2) (rk4, precomputed per point set)
    m.cell_masses(t, k=8)                      # ω_t-masses of the images of a k×k grid of equal squares: all 1/k²
    view = mf.MoserView(P, m, k=10); sx.add(view); sx.play(view.run(1))
"""
from __future__ import annotations

import numpy as np

from ... import draw as _draw
from ...anim.timeline import Animation, Value
from ..theme import T

__all__ = ["MoserFlow", "MoserView"]


class MoserFlow:
    """Moser's isotopy on the flat torus for the density ``f`` (a function of (x, y) arrays, periodic on [0, 1)²,
    positive). It is normalised to mean 1. ``n``: the FFT grid. ``X(x, y, t)``: the Moser vector field;
    ``positions(P0, t)``: the flow ψ_t; ``density(x, y, t)`` = (1 − t) + t f."""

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
        """ψ_t(P0) for t = k/steps, k = 0 … steps: (steps + 1, m, 2), cached per point set."""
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
        """The ω_t-masses of ψ_t(Q) for the k×k squares Q of the grid (each of ω₀-area 1/k²): Moser's theorem says
        they are all 1/k². Each image cell is a polygon (``sub`` points per side), integrated by a fine grid."""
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
    """∫ dens over a simple polygon: a fine grid over its bounding box, masked by an even-odd point test."""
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
    """Moser's flow on the plot ``P`` (window [0, 1]²): the density f as a raster (or ω_t with ``live_density``),
    and a k×k grid of equal ω₀-squares carried by ψ_t (``time``, a Value; ``run``) — crowding where f is large, every
    image cell holding the same ω₁-mass at t = 1. ``tiles``: fill the cells alternately for a checkerboard."""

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
