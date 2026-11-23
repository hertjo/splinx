"""Dynamics, chaos and fractals, from the Mandelbrot set and Julia sets to the logistic map, strange attractors and
iterated function systems.

Iterating a simple rule can produce intricate structure, and this module draws the standard examples. It renders
escape-time fractals (the Mandelbrot set and Julia sets) with smooth colouring and deep zooms, the logistic map's
cobweb and bifurcation diagram, strange attractors integrated for many particles at once, and the attractors of
iterated function systems. Rasters are quick enough for every frame of an animation; attractors are drawn as
trails in a 3D scene.

    P = sx.Plot(0, 0, 960, 540, *sm.complex_window(-0.745 + 0.113j, 0.02, 960 / 540))
    sm.fractal(P, "mandelbrot")                                  # a raster, quick enough for every frame
    sm.fractal(P, "julia", c=-0.8 + 0.156j)
    w = sm.zoom_width(3.5, 2e-6, u)                                    # the width at u in [0, 1] of a smooth deep zoom
    sm.bifurcation(P)                                            # the logistic map's x over r (P's window: r, x)
    cw = sm.Cobweb(P, lambda x: 3.7 * x * (1 - x), 0.2); cw.draw(upto=12.5)
    path = sm.trajectories("lorenz", starts, dt=0.005, steps=4000)  # (steps + 1, particles, 3)
    sm.attractor_trails(S, path, upto=k, length=600)             # glowing trails in a Scene3D
    fl = sm.ODEParticles(S, "lorenz", n=2000, duration=20)        # thousands of particles, coloured by speed
    sx.add(fl); sx.play(fl.run(20), duration=20)                 # (on a Plot: f(x, y) → (u, v))
    pts = sm.ifs("fern", 200_000)                                # points to P.dots(...)

The fractals are coloured by their smooth escape count: bands around the theme's loop (sky, lilac, violet, deep
and back to sky), the set itself in the background colour. Detail ("auto" iterations) grows with the zoom depth;
numpy's doubles hold about 13 digits, so zooms stop below a width of about $10^{-12}$.
"""
from __future__ import annotations

import numpy as np

from .. import draw as _draw
from .theme import _hex_rgb, density_lut, math_theme, phase_lut

__all__ = ["complex_window", "zoom_width", "escape_time", "fractal_rgb", "fractal", "logistic", "bifurcation_rgb", "bifurcation",
           "Cobweb", "SYSTEMS", "trajectories", "attractor_trails", "ODEParticles", "IFS", "ifs"]


# ---------------------------------------------------------------- windows and zooms
def complex_window(center: complex, width: float, aspect: float = 16 / 9) -> tuple[tuple[float, float], tuple[float, float]]:
    """Compute the axis limits of a complex window of a given width and aspect ratio around a centre.

    Returns ``(xlim, ylim)`` of the window ``width`` wide around ``center`` with the ratio width : height = ``aspect``,
    for ``sx.Plot(x0, y0, w, h, *sm.complex_window(c, width, w / h))``."""
    c = complex(center)
    h = width / aspect
    return (c.real - width / 2, c.real + width / 2), (c.imag - h / 2, c.imag + h / 2)


def zoom_width(w0: float, w1: float, u: float) -> float:
    r"""The width at a moment of a smooth exponential zoom between two widths.

    Returns the width at $u \in [0, 1]$ of a zoom from width $w_0$ to $w_1$ (``w0``, ``w1``):

    $$w(u) = w_0 \left(\frac{w_1}{w_0}\right)^{u},$$

    so every second magnifies by the same factor (a linear width would rush the start and crawl at the end)."""
    u = min(1.0, max(0.0, float(u)))
    return float(w0 * (w1 / w0) ** u)


# ---------------------------------------------------------------- escape-time fractals
def _auto_iters(width: float) -> int:
    """Iterations for a window ``width`` wide: more detail is needed the deeper the zoom."""
    depth = max(0.0, np.log10(3.5 / max(width, 1e-300)))
    return int(min(6000, 120 + 90 * depth ** 1.25))


def escape_time(z0, c, iters: int = 200, bailout: float = 1e3, interior_check: bool = False) -> np.ndarray:
    r"""Compute smooth escape counts of the quadratic iteration for arrays of parameters and starting points.

    The iteration is $z \mapsto z^2 + c$ from ``z0`` (arrays broadcast together). The smooth count is

    $$k + 1 - \log_2 \log \lvert z_k\rvert$$

    at the first $k$ where $\lvert z_k\rvert$ passes ``bailout``, and NaN for points that stay bounded for ``iters``
    steps. Only the points still bounded are iterated; ``interior_check`` skips the Mandelbrot set's main cardioid
    and period-2 bulb (for $z_0 = 0$), where most of the time would otherwise go."""
    z0, c = np.broadcast_arrays(np.asarray(z0, complex), np.asarray(c, complex))
    shape = z0.shape
    z, cc = z0.ravel().copy(), c.ravel().copy()
    out = np.full(z.size, np.nan)
    idx = np.arange(z.size)
    if interior_check:
        q = (cc.real - 0.25) ** 2 + cc.imag ** 2
        inside = (q * (q + (cc.real - 0.25)) <= 0.25 * cc.imag ** 2) | ((cc.real + 1) ** 2 + cc.imag ** 2 <= 1 / 16)
        z, cc, idx = z[~inside], cc[~inside], idx[~inside]
    b2 = bailout * bailout
    for k in range(int(iters)):
        z = z * z + cc
        m2 = z.real * z.real + z.imag * z.imag
        esc = m2 > b2
        if esc.any():
            with np.errstate(all="ignore"):
                out[idx[esc]] = k + 1 - np.log2(0.5 * np.log(m2[esc]))
            keep = ~esc
            z, cc, idx = z[keep], cc[keep], idx[keep]
            if not idx.size:
                break
    return out.reshape(shape)


def _size(P, res):
    """The raster's pixels (nx, ny) at ``res`` pixels per pt ("auto": the output's, see ``sm.domain.FILE_RES``)."""
    from .domain import _raster_res
    res = _raster_res(P.w, P.h) if res == "auto" else float(res)
    return max(2, int(round(P.w * res))), max(2, int(round(P.h * res)))


def _supersample(nx, ny, ss, auto=2):
    """Samples per pixel along each axis: ``ss``, or ("auto") ``auto`` while the samples stay under 4 × MAX_PIXELS."""
    if ss != "auto":
        return max(1, int(ss))
    from .domain import MAX_PIXELS
    return max(1, min(int(auto), int(np.sqrt(4 * MAX_PIXELS / (nx * ny)))))


def _downsample(a, ss):
    """Area average of ``ss`` × ``ss`` blocks of a (rows, cols, ...) array."""
    if ss == 1:
        return a
    ny, nx = a.shape[0] // ss, a.shape[1] // ss
    return a.reshape((ny, ss, nx, ss) + a.shape[2:]).mean(axis=(1, 3))


def _box(a, k, axis):
    """The mean over ``k`` neighbours along ``axis`` (a box filter, the same size; cumulative sums)."""
    a = np.moveaxis(a, axis, 0)
    c = np.concatenate([np.zeros((1,) + a.shape[1:]), np.cumsum(a, 0)], 0)
    n = a.shape[0]
    i = np.arange(n)
    lo, hi = np.clip(i - k // 2, 0, n), np.clip(i - k // 2 + k, 0, n)
    return np.moveaxis((c[hi] - c[lo]) / k, 0, axis)


def _plane(P, nx, ny):
    """Pixel centres of P's window, rows top to bottom."""
    x = P.xa + (np.arange(nx) + 0.5) / nx * (P.xb - P.xa)
    y = P.yb - (np.arange(ny) + 0.5) / ny * (P.yb - P.ya)
    return x[None, :] + 1j * y[:, None]


def fractal_rgb(P, kind: str = "mandelbrot", c: complex = -0.8 + 0.156j, iters: int | str = "auto",
                res: float | str = "auto", coloring: str = "glow", cycle: float | None = None, stops=None,
                inside: str | None = None, supersample: int | str = "auto") -> np.ndarray:
    """Render the Mandelbrot set or a Julia set over a plot's window as an RGB array.

    The result is uint8 (rows top to bottom) at ``res`` pixels per pt ("auto": the output's device pixels, 1 while
    previewing, 4 in a document written to a file, a video's render scale). Each pixel is the average of
    ``supersample`` × ``supersample`` samples ("auto": 2 × 2), so the set's edge is anti-aliased. ``kind`` is "mandelbrot" ($c$ = each point, $z_0 = 0$) or "julia" ($z_0$ = each point, this ``c``).
    ``coloring``:

    - "glow": dark far out, brightening towards the set's edge through deep, violet, sky and lilac, measured from the
      frame's own fastest escape so deep zooms stay dark;
    - "density": the same ramp on the raw counts;
    - "bands": the count around the theme's loop, ``cycle`` counts per turn.

    ``inside`` is the set's colour (default the background)."""
    if kind not in ("mandelbrot", "julia"):
        raise ValueError('kind: "mandelbrot" or "julia"')
    if coloring not in ("glow", "bands", "density"):
        raise ValueError('coloring: "glow", "bands" or "density"')
    nx, ny = _size(P, res)
    ss = _supersample(nx, ny, supersample)
    n = _auto_iters(abs(P.xb - P.xa)) if iters == "auto" else int(iters)
    grid = _plane(P, nx * ss, ny * ss)
    if kind == "mandelbrot":
        nu = escape_time(0j, grid, n, interior_check=True)
    else:
        nu = escape_time(grid, complex(c), n)
    out = np.empty(nu.shape + (3,))
    bounded = np.isnan(nu)
    if coloring == "bands":
        lut = phase_lut(512, stops)
        per = cycle or max(12.0, 4.0 * np.sqrt(n))
        t = np.sqrt(np.maximum(nu, 0.0)) * np.sqrt(per) / per  # spaced out deeper in
        out[...] = lut[(np.nan_to_num(t) * 512).astype(int) % 512]
    elif coloring == "density":
        lut = density_lut(512, stops)
        t = np.log1p(np.nan_to_num(nu)) / np.log1p(n)
        out[...] = lut[np.clip((t * 511).astype(int), 0, 511)]
    else:
        lut = density_lut(512, stops)
        lo = np.nanmin(nu) if (~bounded).any() else 0.0
        hi = np.nanpercentile(nu, 99.5) if (~bounded).any() else 1.0
        t = np.log1p(np.maximum(np.nan_to_num(nu) - lo, 0.0)) / np.log1p(max(hi - lo, 1.0))
        out[...] = lut[np.clip((t ** 1.15 * 511).astype(int), 0, 511)]
    out[bounded] = 255.0 * _hex_rgb(inside or math_theme().bg)  # _hex_rgb gives 0–1
    return np.clip(_downsample(out, ss) + 0.5, 0, 255).astype(np.uint8)


def fractal(P, kind: str = "mandelbrot", c: complex = -0.8 + 0.156j, name: str = "fractal", **options):
    """Draw the Mandelbrot set or a Julia set over a plot's window as one image.

    It draws :func:`fractal_rgb`, quick enough for every frame of a zoom."""
    rgb = fractal_rgb(P, kind, c, **options)
    return _draw.image(rgb, P.x0, P.y0, P.w, P.h, name, smooth=True)


# ---------------------------------------------------------------- the logistic map
def logistic(r):
    r"""The logistic map $x \mapsto r x (1 - x)$ for parameter ``r``."""
    return lambda x: r * x * (1 - x)


def bifurcation_rgb(P, f=None, seeds: int | str = "auto", transient: int = 600, keep: int = 250,
                    res: float | str = "auto", gamma: float = 0.5, stops=None, supersample: int | str = "auto",
                    density: float = 24.0, dot: float = 0.5) -> np.ndarray:
    r"""Render the bifurcation diagram of a one-parameter family of maps over a plot's window as an RGB array.

    For each parameter $r$ (x axis) it shows where the orbit of $x \mapsto f(r, x)$ settles (y axis), as a
    density (background, deep, violet, sky, lilac; ``gamma`` brightens the faint parts). ``f(r, x)`` defaults to the
    logistic map. The result is uint8 RGB at ``res`` pixels per pt ("auto": the output's device pixels, as in
    :func:`fractal_rgb`), each pixel the average of ``supersample`` × ``supersample`` sub-pixels ("auto": 2 × 2),
    so thin branches are sharp and anti-aliased. Every sub-pixel column is iterated at once, ``seeds`` orbits each
    at parameters spread over the column's width ("auto": enough for about ``density`` points per sub-pixel over
    the full height, so a chaotic band is a smooth density), ``transient`` steps dropped and ``keep`` counted. Each
    point covers a square ``dot`` pt wide, so a periodic orbit's branches are that thick at any resolution."""
    nx, ny = _size(P, res)
    ss = _supersample(nx, ny, supersample)
    key = None
    if f is None:                                    # the logistic map's picture is the same in every frame
        key = (P.xa, P.xb, P.ya, P.yb, nx, ny, ss, seeds, transient, keep, gamma, str(stops), density, dot, P.w)
        if key in _BIFURCATIONS:
            return _BIFURCATIONS[key].copy()
    f = f or (lambda r, x: r * x * (1 - x))
    FX, FY = nx * ss, ny * ss
    keep = max(1, int(keep))
    m = max(1, int(np.ceil(density * FY / keep))) if seeds == "auto" else max(1, int(seeds))
    rng = np.random.default_rng(1)
    hist = np.zeros(FX * FY)
    dr = (P.xb - P.xa) / FX
    span = P.yb - P.ya
    chunk = max(1, int(4_000_000 // (m * 8)))                                  # columns per pass: bounded memory
    with np.errstate(all="ignore"):
        for c0 in range(0, FX, chunk):
            cols = np.arange(c0, min(FX, c0 + chunk))
            r = P.xa + (cols[None, :] + rng.random((m, len(cols)))) * dr        # spread over each column's width
            x = rng.uniform(0.05, 0.95, r.shape)
            for _ in range(int(transient)):
                x = f(r, x)
            base = cols[None, :].repeat(m, 0).ravel()
            batch = []
            for k in range(keep):
                x = f(r, x)
                row = np.floor((P.yb - x.ravel()) / span * FY)
                ok = (row >= 0) & (row < FY)                                    # NaN compares False
                batch.append(row[ok].astype(np.int64) * FX + base[ok])
                if len(batch) == 16 or k == keep - 1:
                    hist += np.bincount(np.concatenate(batch), minlength=FX * FY)
                    batch = []
    hist = hist.reshape(FY, FX)
    k = max(1, int(round(float(dot) * FX / max(P.w, 1e-9))))                  # the dot, in sub-pixels
    if k > 1:
        hist = _box(_box(hist, k, 0), k, 1)
    hit = hist[hist > 0]
    hist /= max(1e-12, np.percentile(hit, 99) if hit.size else 1.0)  # the densest 1 % saturate, the rest shows
    lut = density_lut(512, stops).astype(float)
    rgb = lut[np.clip((np.minimum(hist, 1.0) ** gamma * 511).astype(int), 0, 511)]
    out = np.clip(_downsample(rgb, ss) + 0.5, 0, 255).astype(np.uint8)
    if key is not None:
        if len(_BIFURCATIONS) > 4:
            _BIFURCATIONS.clear()
        _BIFURCATIONS[key] = out
    return out


_BIFURCATIONS: dict = {}


def bifurcation(P, f=None, name: str = "bifurcation", **options):
    """Draw the bifurcation diagram over a plot's window as one image.

    It draws :func:`bifurcation_rgb`."""
    return _draw.image(bifurcation_rgb(P, f, **options), P.x0, P.y0, P.w, P.h, name, smooth=True)


class Cobweb:
    r"""The cobweb plot of an iterated map of the interval, revealed step by step.

    For $x \mapsto f(x)$ from ``x0`` on the plot ``P`` it draws the graph, the diagonal $y = x$ and the staircase

    $$(x_0, x_0) \to (x_0, x_1) \to (x_1, x_1) \to \cdots$$

    ``draw(upto)`` shows ``upto`` steps (a float reveals the next one partway, for animations); ``orbit`` is
    $x_0, x_1, \dots$"""

    def __init__(self, P, f, x0: float, steps: int = 40):
        self.P, self.f = P, f
        xs = [float(x0)]
        for _ in range(int(steps)):
            xs.append(float(f(xs[-1])))
        self.orbit = np.array(xs)

    def path(self, upto: float | None = None) -> np.ndarray:
        """The staircase's vertices (data coordinates) for ``upto`` steps (all by default)."""
        n = len(self.orbit) - 1
        upto = n if upto is None else min(float(upto), n)
        pts = [(self.orbit[0], self.orbit[0])]
        for k in range(int(np.floor(upto))):
            a, b = self.orbit[k], self.orbit[k + 1]
            pts += [(a, b), (b, b)]
        frac = upto - np.floor(upto)
        if frac > 0 and int(upto) < n:
            k = int(upto)
            a, b = self.orbit[k], self.orbit[k + 1]
            s = 2 * frac  # first the vertical leg, then the horizontal one
            pts.append((a, a + (b - a) * min(1.0, s)))
            if s > 1:
                pts.append((a + (b - a) * (s - 1), b))
        return np.array(pts)

    def draw(self, upto: float | None = None, col: str | None = None, curve: str | None = None, w: float = 1.1,
             glow=None, samples: int = 400):
        """The graph of $f$ (``curve`` colour), the diagonal and the staircase up to ``upto`` steps (``col``, a soft
        glow by default; ``glow=False``: none, ``glow=True``: the full one) on the plot."""
        t = math_theme()
        P = self.P
        xs = np.linspace(P.xa, P.xb, samples)
        with np.errstate(all="ignore"):
            P.line(xs, np.asarray(self.f(xs), float), col=curve or t.sky, w=1.6)
        P.line([P.xa, P.xb], [P.xa, P.xb], col=t.soft, w=0.8, dash=[3, 3])
        pts = self.path(upto)
        if len(pts) > 1:
            soft = {"size": 4.0, "opacity": 55}
            P.line(pts[:, 0], pts[:, 1], col=col or t.lilac, w=w, decimate=False,
                   glow=soft if glow is None else (glow or None))


# ---------------------------------------------------------------- strange attractors
SYSTEMS = {
    "lorenz": (lambda X, s=10.0, r=28.0, b=8 / 3: np.stack(
        [s * (X[..., 1] - X[..., 0]), X[..., 0] * (r - X[..., 2]) - X[..., 1], X[..., 0] * X[..., 1] - b * X[..., 2]], -1),
        (0.1, 0.0, 20.0)),
    "rossler": (lambda X, a=0.2, b=0.2, c=5.7: np.stack(
        [-X[..., 1] - X[..., 2], X[..., 0] + a * X[..., 1], b + X[..., 2] * (X[..., 0] - c)], -1), (0.1, 0.0, 0.0)),
    "thomas": (lambda X, b=0.208186: np.stack(
        [np.sin(X[..., 1]) - b * X[..., 0], np.sin(X[..., 2]) - b * X[..., 1], np.sin(X[..., 0]) - b * X[..., 2]], -1),
        (0.1, 0.0, 0.0)),
    "aizawa": (lambda X, a=0.95, b=0.7, c=0.6, d=3.5, e=0.25, f=0.1: np.stack(
        [(X[..., 2] - b) * X[..., 0] - d * X[..., 1], d * X[..., 0] + (X[..., 2] - b) * X[..., 1],
         c + a * X[..., 2] - X[..., 2] ** 3 / 3 - (X[..., 0] ** 2 + X[..., 1] ** 2) * (1 + e * X[..., 2])
         + f * X[..., 2] * X[..., 0] ** 3], -1), (0.1, 0.0, 0.0)),
}
"""Named systems dX/dt = F(X): ``(F, a typical start)``; F takes (..., 3) arrays and its parameters as keywords."""


def trajectories(system, starts=None, dt: float = 0.005, steps: int = 4000, **params) -> np.ndarray:
    r"""Integrate trajectories of an autonomous system in space for many particles at once.

    Solves $\dot X = F(X)$ by fourth-order Runge–Kutta, every particle at once. ``system`` is a name of
    :data:`SYSTEMS` or a function of (..., 3) arrays; ``starts`` is (n, 3) (default: the system's typical start, one
    particle); ``params`` go to $F$ (``rho=…`` for Lorenz: ``r=…``). Returns (steps + 1, n, 3)."""
    if isinstance(system, str):
        if system not in SYSTEMS:
            raise ValueError(f"system: one of {', '.join(SYSTEMS)} or a function, not {system!r}")
        F, start = SYSTEMS[system]
    else:
        F, start = system, (0.1, 0.0, 0.0)
    X = np.atleast_2d(np.asarray(start if starts is None else starts, float))
    out = np.empty((int(steps) + 1,) + X.shape)
    out[0] = X
    h = float(dt)
    for k in range(int(steps)):
        k1 = F(X, **params)
        k2 = F(X + 0.5 * h * k1, **params)
        k3 = F(X + 0.5 * h * k2, **params)
        k4 = F(X + h * k3, **params)
        X = X + h / 6.0 * (k1 + 2 * k2 + 2 * k3 + k4)
        out[k + 1] = X
    return out


def attractor_trails(S, path, upto: int | None = None, length: int = 400, colors=None, w: float = 1.4,
                     glow=True, pieces: int = 6, head: float | None = 3.0):
    """Draw glowing trails of many particles along their trajectories in a 3D scene.

    ``path`` is (steps + 1, n, 3) from :func:`trajectories`; ``S`` is the 3D scene. Each particle's last ``length``
    steps up to step ``upto`` (default the end) are drawn, fading towards the tail in ``pieces`` parts, with a dot of
    radius ``head`` at its head. ``colors``: one per particle (default the theme's sky, lilac, violet in turn)."""
    t = math_theme()
    path = np.asarray(path, float)
    n_steps, n = path.shape[0], path.shape[1]
    upto = n_steps - 1 if upto is None else int(min(max(upto, 1), n_steps - 1))
    a = max(0, upto - int(length))
    cols = colors or [t.sky, t.lilac, t.violet]
    edges = np.linspace(a, upto, pieces + 1).astype(int)
    for i in range(n):
        col = cols[i % len(cols)]
        sx_, sy_, _ = S.proj(path[a:upto + 1, i, 0], path[a:upto + 1, i, 1], path[a:upto + 1, i, 2])
        pts = np.c_[sx_, sy_]
        for p in range(pieces):  # older parts fainter
            lo, hi = edges[p] - a, edges[p + 1] - a + 1
            if hi - lo > 1:
                _draw.poly(pts[lo:hi], stroke=col, width=w, fill=None, opacity=round(100 * (p + 1) / pieces),
                           glow=glow if p == pieces - 1 else None)
        if head:
            _draw.circle(pts[-1, 0], pts[-1, 1], head, fill="#FFFFFF", stroke=None, glow={"color": col, "size": 10})


# ---------------------------------------------------------------- particles following an ODE
class ODEParticles:
    r"""Thousands of particles following an ODE, with fading trails coloured by their speed, as a drawing function.

    On a plot ``P`` the system is planar, ``f(x, y)`` returning ``(u, v)``; in a 3D scene (``sx.Scene3D``) it is
    $\dot X = F(X)$ in space, a name of :data:`SYSTEMS` or a function of (..., 3) arrays, with ``params`` going to
    it (Lorenz: ``s``, ``r``, ``b``). ``starts`` (n, 2 or 3) places the particles; without them ``n`` start at random (seeded by
    ``seed``): over the plot's window, or in a ball of radius ``spread`` round the system's typical start.

    The paths are integrated once, every particle at once, by fourth-order Runge–Kutta with step ``dt`` up to
    ``duration`` (``fl.paths``, (steps + 1, n, d)). ``fl.time`` is a Value: ``fl.run(T)`` lets $T$ time units pass,
    and each frame draws the particles where they are then, each with a trail of its last ``trail`` time units fading
    in ``pieces`` parts towards its tail. Between steps the positions are interpolated: ``interp="hermite"`` (default)
    by the cubic through the two steps with the velocities there (``fl.velocities``, the field at the steps), an
    error of order $h^4$ in the step $h$ like the steps' own; ``"linear"`` along the straight chord, order $h^2$. The
    trails are sampled on the same curve.

    ``color="speed"`` colours each particle by its speed on a ramp from slow to fast (``ramp``: hex stops; default
    the theme's violet, sky, lilac and white), split into ``classes`` colours, so the cost of a frame does not grow
    with the number of particles; the speed scale is fixed for the whole run (its 95th percentile is the top).
    ``color="seed"`` gives each particle one of ``ramp``'s colours by its index, any other string one colour for
    all. ``dot`` is the dot radius (0: no dots), ``width`` the trail width, ``glow`` a glow on the newest piece.
    """

    def __init__(self, P, f, starts=None, n: int = 1000, seed: int = 0, dt: float = 0.01, duration: float = 10.0,
                 trail: float = 0.5, color: str = "speed", ramp=None, classes: int = 8, dot: float = 1.1,
                 width: float = 0.8, pieces: int = 4, glow=None, spread: float = 2.0, interp: str = "hermite",
                 **params):
        from ..anim.timeline import Value
        if interp not in ("hermite", "linear"):
            raise ValueError('interp: "hermite" or "linear"')
        self.interp = interp
        self.P, self.dim = P, (3 if hasattr(P, "proj") and not hasattr(P, "xa") else 2)
        rng = np.random.default_rng(seed)
        steps = max(1, int(np.ceil(float(duration) / float(dt))))
        if starts is None:
            if self.dim == 2:
                starts = np.c_[rng.uniform(P.xa, P.xb, n), rng.uniform(P.ya, P.yb, n)]
            else:
                c = np.asarray(SYSTEMS[f][1] if isinstance(f, str) else (0.1, 0.0, 0.0), float)
                v = rng.normal(size=(n, 3))
                starts = c + spread * v / np.linalg.norm(v, axis=1, keepdims=True) * rng.random((n, 1)) ** (1 / 3)
        starts = np.atleast_2d(np.asarray(starts, float))
        if starts.shape[1] != self.dim:
            raise ValueError(f"starts: (n, {self.dim}) for {'a plot' if self.dim == 2 else 'a 3D scene'}")
        if starts.shape[0] * (steps + 1) * self.dim > 60_000_000:
            raise ValueError("ODEParticles: particles × steps too large (over 20 million positions): fewer "
                             "particles, a larger dt or a shorter duration")
        if self.dim == 2:
            from .multivar import _field_of, flow_paths
            self.paths = flow_paths(f, starts, dt=float(dt), steps=steps)
            field = _field_of(None, f)

            def F(X):
                with np.errstate(all="ignore"):
                    u, w = field(X[..., 0], X[..., 1])
                V = np.stack(np.broadcast_arrays(np.asarray(u, float), np.asarray(w, float), X[..., 0])[:2], -1)
                return np.where(np.isfinite(V), V, 0.0)
        else:
            self.paths = trajectories(f, starts, dt=float(dt), steps=steps, **params)
            G = SYSTEMS[f][0] if isinstance(f, str) else f

            def F(X):
                with np.errstate(all="ignore"):
                    return np.asarray(G(X, **params), float)
        # the velocity at every step (the field there; Runge–Kutta's first stage), for the Hermite cubic between steps
        self.velocities = F(self.paths) if interp == "hermite" else None
        self.dt = float(dt)
        v = np.linalg.norm(np.diff(self.paths, axis=0), axis=-1) / self.dt          # (steps, n) speeds
        self._speed = np.concatenate([v, v[-1:]], 0)
        fin = self._speed[np.isfinite(self._speed)]
        self.vmax = float(np.percentile(fin, 95)) if fin.size else 1.0
        self.time = Value(0.0)
        self._target = 0.0
        self.trail, self.color, self.classes, self.dot, self.width = float(trail), color, int(classes), dot, width
        self.pieces, self.glow = max(1, int(pieces)), glow
        t = math_theme()
        stops = tuple(ramp or (t.violet, t.sky, t.lilac, "#FFFFFF"))
        lut = density_lut(max(self.classes, 2), stops=stops)
        self._ramp = ["#%02X%02X%02X" % tuple(c) for c in lut]
        self.__name__ = "ODEParticles"

    def run(self, duration: float, ease="linear"):
        """Let ``duration`` time units pass (linear by default: the particles keep their speed)."""
        self._target = min(self._target + float(duration), (len(self.paths) - 1) * self.dt)
        return self.time.to(self._target, ease)

    def _at(self, time):
        s = float(np.clip((float(self.time()) if time is None else float(time)) / self.dt, 0, len(self.paths) - 1))
        k = min(int(np.floor(s)), len(self.paths) - 2) if len(self.paths) > 1 else 0
        return s, k

    def _interp(self, s, k):
        """Positions at step coordinates ``s`` (m,) with ``k`` = the steps they follow: (m, n, d)."""
        u = (s - k)[:, None, None]
        a, b = self.paths[k], self.paths[k + 1]
        if self.interp == "linear":
            return a + u * (b - a)
        u2, u3 = u * u, u * u * u                                          # the cubic Hermite basis
        h00, h10, h01, h11 = 2 * u3 - 3 * u2 + 1, u3 - 2 * u2 + u, 3 * u2 - 2 * u3, u3 - u2
        return h00 * a + h01 * b + self.dt * (h10 * self.velocities[k] + h11 * self.velocities[k + 1])

    def positions(self, time: float | None = None) -> np.ndarray:
        """(n, d) positions at ``time`` (default now; between steps: interpolated, see ``interp``)."""
        s, k = self._at(time)
        if len(self.paths) == 1:
            return self.paths[0]
        if s == k:
            return self.paths[k]
        return self._interp(np.array([s]), np.array([k]))[0]

    def speeds(self, time: float | None = None) -> np.ndarray:
        """(n,) speeds at ``time`` (over the step it is in)."""
        return self._speed[self._at(time)[1]]

    def _classes(self, time):
        n = self.paths.shape[1]
        if self.color == "speed":
            u = np.clip(np.nan_to_num(self.speeds(time)) / max(self.vmax, 1e-300), 0, 1)
            return np.minimum((u * self.classes).astype(int), self.classes - 1), self._ramp
        if self.color == "seed":
            return np.arange(n) % len(self._ramp), self._ramp
        return np.zeros(n, int), [self.color]

    def _page(self, X):
        """Page points (..., 2) of positions (..., d), and a mask of those to draw."""
        P = self.P
        if self.dim == 2:
            q = np.stack([P.X(X[..., 0]), P.Y(X[..., 1])], -1)
            ok = (X[..., 0] >= P.xa) & (X[..., 0] <= P.xb) & (X[..., 1] >= P.ya) & (X[..., 1] <= P.yb)
        else:
            sx_, sy_, _ = P.proj(X[..., 0], X[..., 1], X[..., 2])
            q = np.stack([np.asarray(sx_, float), np.asarray(sy_, float)], -1)
            ok = np.ones(q.shape[:-1], bool)
        return q, ok & np.isfinite(q).all(-1)

    def __call__(self):
        self.draw()

    def draw(self, time: float | None = None):
        """Draw the particles and their trails at ``time`` (default now: ``fl.time``), as a still."""
        now = float(self.time()) if time is None else float(time)
        s, k = self._at(now)
        cur = self.positions(now)
        cls, cols = self._classes(now)
        if self.trail > 0 and s > 0:
            s0 = max(0.0, s - self.trail / self.dt)                        # samples on the same interpolation:
            if self.interp == "hermite":                                   # the cubic, up to 4 a step
                ss = np.linspace(s0, s, int(np.clip(4 * np.ceil(s - s0) + 1, 2, 6 * self.pieces + 1)))
            else:                                                          # the chords' corners, the steps
                j0 = int(np.floor(s0))
                ss = np.unique(np.r_[np.linspace(j0, k, min(k - j0 + 1, 6 * self.pieces)).astype(int), k, s])
            kk = np.minimum(np.floor(ss).astype(int), len(self.paths) - 2)
            seg = self._interp(ss, kk)                                     # (m, n, d), oldest first
            seg[-1] = cur
            q, ok = self._page(seg)
            m = len(seg)
            edges = np.linspace(0, m - 1, self.pieces + 1).round().astype(int)
            for p in range(self.pieces):                                   # older pieces fainter
                lo, hi = edges[p], edges[p + 1] + 1
                if hi - lo < 2:
                    continue
                part, keep = q[lo:hi], ok[lo:hi].all(0)
                op = round(100 * (p + 1) / self.pieces)
                for c in np.unique(cls):
                    sel = np.flatnonzero((cls == c) & keep)
                    if len(sel):
                        _draw.multi(list(np.swapaxes(part[:, sel], 0, 1)), stroke=cols[c], width=self.width,
                                    fill=None, opacity=op if op < 100 else None,
                                    glow=self.glow if p == self.pieces - 1 else None)
        if self.dot:
            q, ok = self._page(cur)
            for c in np.unique(cls):
                sel = np.flatnonzero((cls == c) & ok)
                if len(sel):
                    _draw.dots(q[sel], self.dot, cols[c])


# ---------------------------------------------------------------- iterated function systems
IFS = {
    "fern": ([((0.0, 0.0, 0.0, 0.16), (0.0, 0.0)), ((0.85, 0.04, -0.04, 0.85), (0.0, 1.6)),
              ((0.2, -0.26, 0.23, 0.22), (0.0, 1.6)), ((-0.15, 0.28, 0.26, 0.24), (0.0, 0.44))],
             (0.01, 0.85, 0.07, 0.07)),
    "sierpinski": ([((0.5, 0.0, 0.0, 0.5), (0.0, 0.0)), ((0.5, 0.0, 0.0, 0.5), (0.5, 0.0)),
                    ((0.5, 0.0, 0.0, 0.5), (0.25, 0.433))], (1 / 3, 1 / 3, 1 / 3)),
    "dragon": ([((0.5, -0.5, 0.5, 0.5), (0.0, 0.0)), ((-0.5, -0.5, 0.5, -0.5), (1.0, 0.0))], (0.5, 0.5)),
}
"""Named iterated function systems: ``([((a, b, c, d), (e, f)), …], probabilities)``, each map
(x, y) ↦ (a x + b y + e, c x + d y + f)."""


def ifs(system, n: int = 100_000, seed: int = 0, skip: int = 20) -> np.ndarray:
    """Sample points of an iterated function system's attractor by the chaos game.

    Returns ``n`` points (n, 2), y up; ``system`` is a name of :data:`IFS` or ``(maps, probabilities)``, and the
    first ``skip`` points are dropped. Many orbits run side by side, so even a million points take a moment."""
    maps, probs = IFS[system] if isinstance(system, str) else system
    A = np.array([m[0] for m in maps], float).reshape(-1, 2, 2)
    B = np.array([m[1] for m in maps], float)
    p = np.asarray(probs, float)
    p = p / p.sum()
    rng = np.random.default_rng(seed)
    lanes = 512
    steps = int(np.ceil(n / lanes)) + skip
    X = rng.uniform(0, 1, (lanes, 2))
    out = []
    for k in range(steps):
        pick = rng.choice(len(p), size=lanes, p=p)
        X = np.einsum("nij,nj->ni", A[pick], X) + B[pick]
        if k >= skip:
            out.append(X.copy())
    return np.concatenate(out)[:n]
