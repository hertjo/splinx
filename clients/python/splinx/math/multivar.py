r"""Functions of two variables, shown through level sets, gradient fields, gradient and Langevin flows, and surfaces
with their contours.

A function $f(x, y)$ can be read from above, as level sets and the gradient field crossing them, or from the
side, as a surface. This module draws both views on a :class:`~splinx.draw.Plot` or in a 3D scene, and animates
particles that descend the gradient or sample a distribution by Langevin dynamics. It works with the
distributions of ``splinx.math.prob`` (any object with a ``score`` method) and builds on the one-variable tools
of :mod:`~splinx.math.calculus`.

    sm.level_sets(P, f, levels=12)               # level sets for 12 values, coloured violet (low) to sky (high)
    sm.gradient_field(P, f)                      # the gradient as arrows (or field=…: any vector field)
    fl = sm.GradientFlow(P, f, starts)           # descent paths along minus the gradient (rk4), with trails
    sx.add(fl); sx.play(fl.run(3.0))
    g = sm.prob.GMM([0.5, 0.5], [(-1, 0), (1.2, 0.5)], 0.36)
    fl = sm.GradientFlow(P, field=g, starts=g.sample(300), noise=1.0)   # Langevin on the score of g
    sm.level_sets(P, sm.planar(g.logpdf))       # a function of points (…, 2) as a function of (x, y)
    sm.surface_with_levels(S, f, levels=10)      # S a Scene3D: the surface, contours on it and on the floor

The flows are precomputed once (:func:`flow_paths`: rk4 for a deterministic field, Euler–Maruyama for the
Langevin dynamics

$$dX = s(X)\,dt + \sqrt{2T}\,dW$$

with $s$ the field and $T$ the temperature) and only looked up per frame, so hundreds of particles stay cheap.
"""
from __future__ import annotations

import numpy as np

from .. import draw as _draw
from ..anim.timeline import Animation, Value
from .sampling import clip_polyline
from .theme import T

__all__ = ["level_sets", "level_colors", "gradient", "gradient_field", "flow_paths", "GradientFlow", "planar",
           "surface_with_levels"]


def _box(P) -> tuple:
    return (P.x0, P.y0, P.x0 + P.w, P.y0 + P.h)


def _fkey(f):
    """A cache key for a function: bound methods (g.logpdf) are new objects on every access, so key them by their
    instance and function (and planar(g) by g's)."""
    f = getattr(f, "planar_of", f)
    self_, func = getattr(f, "__self__", None), getattr(f, "__func__", None)
    return (id(self_), id(func)) if func is not None else id(f)


def _same(a, b) -> bool:
    return _fkey(a) == _fkey(b)


def _f2(f, X, Y):
    with np.errstate(all="ignore"):
        return np.asarray(f(X, Y), float) * np.ones_like(X)


# ---------------------------------------------------------------- level sets
_LEVELS: dict = {}


def _grid(P, n):
    nx = int(n)
    ny = max(8, int(round(n * P.h / max(P.w, 1e-9))))
    xs = np.linspace(P.xa, P.xb, nx)
    ys = np.linspace(P.ya, P.yb, ny)
    return xs, ys


def _levels(F, levels):
    if np.ndim(levels) == 0:
        k = int(levels)
        fin = F[np.isfinite(F)]
        if not fin.size:
            return np.linspace(0.0, 1.0, k + 2)[1:-1]
        # at even quantiles of f over the window: the sets spread evenly by area, however steep f gets
        return np.unique(np.quantile(fin, np.linspace(0.0, 1.0, k + 2)[1:-1]))
    return np.asarray(levels, float)


def level_colors(levels, low: str | None = None, high: str | None = None) -> list:
    """Colours for a number of levels from low to high, violet to sky by default.

    The ramp is interpolated in OKLab, from violet to sky or from ``low`` to ``high``."""
    from ..anim.morphs import lerp_color
    t = T()
    lv = np.asarray(levels, float)
    if len(lv) < 2:
        return [high or t.sky] * len(lv)
    u = (lv - lv.min()) / (lv.max() - lv.min())
    return [lerp_color(low or t.violet, high or t.sky, float(x)) for x in u]


def contours(f, xs, ys, levels) -> list:
    r"""Trace the level lines of sampled values on a grid by marching squares.

    Returns ``[(level, [polyline (k, 2) in data units, …]), …]`` on the grid ``xs`` $\times$ ``ys``."""
    from ..plot.axes import contour_lines
    X, Y = np.meshgrid(xs, ys)
    F = _f2(f, X, Y)
    levels = _levels(F, levels)
    return [(float(c), [L for L in contour_lines(F, xs, ys, c) if len(L) > 1]) for c in levels]


def level_sets(P, f, levels=12, n: int = 160, colors=None, width: float = 1.0, opacity=None, groups: int = 5,
               cache: bool = True) -> list:
    """Draw the level sets of a function of two variables on a plot.

    The level sets $f(x, y) = c$ are drawn on the plot ``P`` ($f$ takes numpy arrays), by marching squares on an
    $n$-wide grid over the window, clipped. ``levels`` is a count (at even quantiles of $f$ on the window, so they
    spread evenly by area) or the values. They are coloured violet (low) to sky (high), or ``colors`` (one colour, or
    one per level), and drawn as at most ``groups`` paths (levels binned by colour). Cached by (f, window, n, levels).
    Returns ``[(c, [polylines in data units]), …]``."""
    key = (_fkey(f), P.x0, P.y0, P.w, P.h, P.xa, P.xb, P.ya, P.yb, n,
           levels if np.ndim(levels) == 0 else tuple(np.asarray(levels, float)))
    got = _LEVELS.get(key) if cache else None
    if got is None or not _same(got[0], f):
        xs, ys = _grid(P, n)
        sets = contours(f, xs, ys, levels)
        box = _box(P)
        runs = [[r for L in lines for r in clip_polyline(np.c_[P.X(L[:, 0]), P.Y(L[:, 1])], box)]
                for _, lines in sets]
        got = (f, sets, runs)
        if cache:
            if len(_LEVELS) > 64:
                _LEVELS.clear()
            _LEVELS[key] = got
    _, sets, runs = got
    lv = [c for c, _ in sets]
    if colors is None:
        cols = level_colors(lv)
    elif isinstance(colors, str):
        cols = [colors] * len(lv)
    else:
        cols = list(colors)
    # bin by colour: neighbouring levels share a path
    m = max(1, min(groups, len(lv)))
    bins: dict = {}
    for i, (c, r) in enumerate(zip(cols, runs)):
        b = int(i * m / max(1, len(lv)))
        bins.setdefault(b, (cols[min(len(cols) - 1, int((b + 0.5) * len(lv) / m))], []))[1].extend(r)
    for col, rr in bins.values():
        if rr:
            look = {"stroke": col, "width": width, "fill": None}
            if opacity is not None:
                look["opacity"] = opacity
            _draw.multi(rr, **look)
    return sets


# ---------------------------------------------------------------- gradients
def gradient(f, X, Y, h: float | None = None):
    r"""Compute the gradient of a function of two variables at arrays of points.

    Returns $\nabla f = (f_x, f_y)$ at the points (X, Y): the complex step on each variable when $f$ takes complex
    numbers, else central differences."""
    X, Y = np.asarray(X, float), np.asarray(Y, float)
    s = 1e-20
    try:
        with np.errstate(all="ignore"):
            gx = np.asarray(f(X + 1j * s, Y + 0j))
            gy = np.asarray(f(X + 0j, Y + 1j * s))
        if np.iscomplexobj(gx) and np.iscomplexobj(gy):
            fx, fy = gx.imag / s * np.ones_like(X), gy.imag / s * np.ones_like(X)
            e = 1e-6 * np.maximum(1.0, np.abs(X))
            cx = (_f2(f, X + e, Y) - _f2(f, X - e, Y)) / (2 * e)
            if np.allclose(fx, cx, rtol=1e-4, atol=1e-6 * (1 + np.nanmax(np.abs(cx)))):
                return fx, fy
    except (TypeError, ValueError, AttributeError):
        pass
    hx = (1e-5 * np.maximum(1.0, np.abs(X))) if h is None else h
    hy = (1e-5 * np.maximum(1.0, np.abs(Y))) if h is None else h
    return ((_f2(f, X + hx, Y) - _f2(f, X - hx, Y)) / (2 * hx),
            (_f2(f, X, Y + hy) - _f2(f, X, Y - hy)) / (2 * hy))


def planar(g):
    """Turn a function of points of shape (…, 2) into a function of x and y.

    The function ``g(X)`` (as ``sm.prob.GMM.logpdf``, ``.pdf`` or ``.score``) becomes a function of (x, y): scalar
    results stay arrays, vector results (…, 2) become (u, v)."""
    def h(x, y):
        x, y = np.broadcast_arrays(np.asarray(x, float), np.asarray(y, float))
        r = np.asarray(g(np.stack([x, y], -1)))
        if r.shape == x.shape + (2,):
            return r[..., 0], r[..., 1]
        return r
    h.planar_of = g
    return h


def _field_of(f, field, sign=1.0):
    if field is not None:
        score = getattr(field, "score", None)
        return planar(score) if callable(score) else field
    return lambda X, Y: tuple(sign * g for g in gradient(f, X, Y))


def gradient_field(P, f=None, field=None, n: int = 16, length: float | None = None, color: str | None = None,
                   width: float = 1.0, head: float = 3.6, scale: str = "sqrt", opacity=None) -> tuple:
    r"""Draw the gradient of a function, or any vector field, as arrows on a grid over a plot.

    The arrows show $\nabla f$, or ``field(x, y)`` returning (u, v), or an object's ``score``, on an $n$-wide grid
    over the plot ``P``, as one path of shafts and one of heads. ``length`` is the longest arrow in pt (default 85 per
    cent of the spacing). ``scale``: "sqrt" (length proportional to $\sqrt{\lvert v\rvert}$, so weak arrows still
    show), "linear" or "unit" (all the same length). Returns (X, Y, U, V)."""
    t = T()
    F = _field_of(f, field)
    nx = int(n)
    ny = max(2, int(round(n * P.h / max(P.w, 1e-9))))
    dx, dy = (P.xb - P.xa) / nx, (P.yb - P.ya) / ny
    X, Y = np.meshgrid(P.xa + dx * (np.arange(nx) + 0.5), P.ya + dy * (np.arange(ny) + 0.5))
    with np.errstate(all="ignore"):
        U, V = (np.asarray(a, float) * np.ones_like(X) for a in F(X, Y))
    # in pt (y down)
    su, sv = U * P.w / (P.xb - P.xa), -V * P.h / (P.yb - P.ya)
    mag = np.hypot(su, sv)
    ok = np.isfinite(mag) & (mag > 0)
    if not ok.any():
        return X, Y, U, V
    spacing = min(P.w / nx, P.h / ny)
    Lmax = 0.85 * spacing if length is None else float(length)
    top = mag[ok].max()
    rel = {"sqrt": np.sqrt(mag / top), "linear": mag / top, "unit": np.ones_like(mag)}[scale]
    L = Lmax * np.clip(rel, 0.18, 1.0)
    with np.errstate(all="ignore"):
        ux, uy = su / mag, sv / mag
    cx, cy = P.X(X), P.Y(Y)
    x0, y0 = cx - ux * L / 2, cy - uy * L / 2
    x1, y1 = cx + ux * L / 2, cy + uy * L / 2
    hb = np.minimum(head, 0.45 * L)
    bx, by = x1 - ux * hb, y1 - uy * hb
    k = ok.ravel()
    shafts = np.stack([np.c_[x0.ravel(), y0.ravel()], np.c_[bx.ravel(), by.ravel()]], 1)[k]
    w = 0.5 * hb
    heads = np.stack([np.c_[x1.ravel(), y1.ravel()],
                      np.c_[(bx - uy * w).ravel(), (by + ux * w).ravel()],
                      np.c_[(bx + uy * w).ravel(), (by - ux * w).ravel()]], 1)[k]
    look = {} if opacity is None else {"opacity": opacity}
    _draw.multi(list(shafts), stroke=color or t.sky, width=width, fill=None, **look)
    _draw.multi(list(heads), closed=True, fill=color or t.sky, stroke=None, **look)
    return X, Y, U, V


# ---------------------------------------------------------------- flows
def flow_paths(field, starts, dt: float = 0.02, steps: int = 200, noise: float = 0.0, seed: int = 0,
               box=None) -> np.ndarray:
    r"""Integrate the paths of particles moving in a vector field, deterministically or by Langevin dynamics.

    Returns positions (steps + 1, n, 2) of particles from ``starts`` (n, 2) moving in ``field(x, y)`` returning
    (u, v), or in anything with a ``score(X)`` method (as ``sm.prob.GMM``). With ``noise`` $= 0$ they follow
    $x' = F(x)$, with $F$ the field, by classic Runge–Kutta. Otherwise they follow the Langevin dynamics

    $$dX = F(X)\,dt + \sqrt{2T}\,dW, \qquad T = \texttt{noise},$$

    by Euler–Maruyama; with $F = \nabla \log p$ and $T = 1$ the particles sample $p$. ``box``
    ((x0, x1), (y0, y1)): particles that leave it stop there. ``seed`` seeds the noise's random generator."""
    field = _field_of(None, field)
    X = np.array(starts, float).reshape(-1, 2)
    out = np.empty((steps + 1,) + X.shape)
    out[0] = X

    def v(Z):
        with np.errstate(all="ignore"):
            u, w = field(Z[:, 0], Z[:, 1])
        V = np.stack([np.asarray(u, float) * np.ones(len(Z)), np.asarray(w, float) * np.ones(len(Z))], 1)
        return np.where(np.isfinite(V), V, 0.0)
    rng = np.random.default_rng(seed)
    for k in range(steps):
        if noise > 0:
            X = X + dt * v(X) + np.sqrt(2 * noise * dt) * rng.standard_normal(X.shape)
        else:
            k1 = v(X)
            k2 = v(X + 0.5 * dt * k1)
            k3 = v(X + 0.5 * dt * k2)
            k4 = v(X + dt * k3)
            X = X + dt / 6 * (k1 + 2 * k2 + 2 * k3 + k4)
        if box is not None:
            (a, b), (c, d) = box
            X = np.c_[np.clip(X[:, 0], a, b), np.clip(X[:, 1], c, d)]
        out[k + 1] = X
    return out


class GradientFlow:
    r"""Particles following a gradient flow or Langevin dynamics on a plot, with fading trails, as a drawing function.

    On the plot ``P`` each particle is a dot (sky) with a fading trail of its last ``trail`` time units (violet; 0:
    none). The field is $-\nabla f$ (``mode="descent"``), $+\nabla f$ (``"ascent"``), or ``field(x, y)`` returning
    (u, v) as given (a velocity); an object with ``score(X)``, as ``sm.prob.GMM``, gives its score
    $\nabla \log p$. ``noise`` $> 0$ turns it into Langevin dynamics at that temperature (see :func:`flow_paths`):
    with ``field=gmm`` and noise 1 the particles spread into the distribution and stay.

    The paths are computed once (``dt``, up to ``duration``). ``fl.time`` is a Value: ``fl.run(T)`` lets $T$ time
    units pass. ``fl.positions(time)`` gives where the particles are; ``fl.paths`` all of it."""

    def __init__(self, P, f=None, starts=None, field=None, mode: str = "descent", noise: float = 0.0,
                 dt: float = 0.02, duration: float = 10.0, trail: float = 0.6, seed: int = 0, color: str | None = None,
                 trail_color: str | None = None, r: float = 2.2, width: float = 1.0, keep_inside: bool = True):
        if f is None and field is None:
            raise ValueError("GradientFlow: give f (a scalar function) or field")
        if starts is None:
            raise ValueError("GradientFlow: give starts (n, 2)")
        self.P, self.f = P, f
        sign = {"descent": -1.0, "ascent": 1.0}.get(mode)
        if sign is None:
            raise ValueError('mode: "descent" or "ascent"')
        self.field = _field_of(f, field, sign)
        self.dt, self.noise = float(dt), float(noise)
        steps = max(1, int(np.ceil(duration / dt)))
        box = ((P.xa, P.xb), (P.ya, P.yb)) if keep_inside and noise > 0 else None
        self.paths = flow_paths(self.field, starts, self.dt, steps, self.noise, seed, box)
        self.time = Value(0.0)
        self._target = 0.0
        self.trail, self.color, self.trail_color, self.r, self.width = trail, color, trail_color, r, width
        self.__name__ = "GradientFlow"

    def run(self, duration: float, ease="linear") -> Animation:
        """Let ``duration`` time units of the flow pass (linear by default: the particles keep their speed)."""
        self._target = min(self._target + float(duration), (len(self.paths) - 1) * self.dt)
        return self.time.to(self._target, ease)

    def positions(self, time: float | None = None) -> np.ndarray:
        """(n, 2) positions at ``time`` (between steps: interpolated)."""
        s = (float(self.time()) if time is None else float(time)) / self.dt
        k = int(np.clip(np.floor(s), 0, len(self.paths) - 1))
        if k >= len(self.paths) - 1:
            return self.paths[-1]
        u = s - k
        return self.paths[k] + u * (self.paths[k + 1] - self.paths[k])

    def __call__(self):
        t = T()
        P = self.P
        now = float(self.time())
        s = now / self.dt
        k = int(np.clip(np.floor(s), 0, len(self.paths) - 1))
        cur = self.positions(now)
        box = _box(P)
        if self.trail > 0 and k > 0:
            j0 = max(0, k - int(round(self.trail / self.dt)))
            idx = np.unique(np.r_[np.linspace(j0, k, min(k - j0 + 1, 24)).astype(int), k])
            seg = np.concatenate([self.paths[idx], cur[None]], 0)  # (m, n, 2)
            pts = np.stack([P.X(seg[..., 0]), P.Y(seg[..., 1])], -1)
            out = ((pts[..., 0] < box[0]) | (pts[..., 0] > box[2]) | (pts[..., 1] < box[1])
                   | (pts[..., 1] > box[3])).any(0)
            runs = list(np.swapaxes(pts[:, ~out], 0, 1))  # wholly inside: as they are
            for i in np.flatnonzero(out):
                runs += clip_polyline(pts[:, i], box)
            if runs:
                _draw.multi(runs, stroke=self.trail_color or t.violet, width=self.width, fill=None, opacity=55)
        q = np.c_[P.X(cur[:, 0]), P.Y(cur[:, 1])]
        inside = (q[:, 0] >= box[0]) & (q[:, 0] <= box[2]) & (q[:, 1] >= box[1]) & (q[:, 1] <= box[3])
        if inside.any():
            _draw.dots(q[inside], self.r, self.color or t.sky)


# ---------------------------------------------------------------- surfaces
_SURF: dict = {}


def surface_with_levels(S, f, levels=10, n: int = 64, stops=None, floor: bool = True, on_surface: bool = True,
                        width: float = 0.9, place: bool = True, contour_n: int = 120, color: str | None = None,
                        cache: bool = True) -> list:
    """Draw the graph of a function of two variables as a shaded surface in a 3D scene, with its level sets on it and
    on the floor.

    The surface $z = f(x, y)$ is drawn in the :class:`~splinx.three.scene.Scene3D` ``S`` over its box's x and y
    ranges, shaded and coloured by height (violet low, sky, lilac high, or ``stops``). The level sets $f = c$ are
    lifted onto it (ink, or ``color``; hidden parts cut) and projected onto the floor (the box's bottom, soft; drawn
    under the surface, so give the box room below $f$ to see them). ``place`` puts the surface image down (else the
    floor lines are drawn and you call ``S.place()``, then the lifted lines are drawn anyway on top). The rendering is
    cached by (f, camera, panel, levels), so a still surface costs a lookup per frame. Returns the levels
    ``[(c, polylines in data units), …]``."""
    t = T()
    key = (_fkey(f), S.W, S.H, S.ox, S.oy, S.res, tuple(S.box), tuple(S.aspect), tuple(np.round(S.D, 12)),
           tuple(np.round(S.c, 9)), round(float(S.s), 9), levels if np.ndim(levels) == 0 else tuple(levels), n,
           str(stops), contour_n, floor, on_surface)
    got = _SURF.get(key) if cache else None
    if got is None or not _same(got[0], f):
        (x0, x1), (y0, y1), (z0, z1) = S.box
        xs, ys = np.linspace(x0, x1, n), np.linspace(y0, y1, n)
        X, Y = np.meshgrid(xs, ys)
        Z = _f2(f, X, Y)
        st = stops or [(0.0, t.violet), (0.55, t.sky), (1.0, t.lilac)]
        S.surface(X, Y, Z, stops=st, zlim=(np.nanmin(Z), np.nanmax(Z)), shade=0.5)
        sets = contours(f, np.linspace(x0, x1, contour_n), np.linspace(y0, y1, contour_n), levels)
        floor_runs, top_runs = [], []
        if floor:
            for _, lines in sets:
                for L in lines:
                    px, py, _ = S.proj(L[:, 0], L[:, 1], np.full(len(L), z0))
                    floor_runs.append(np.c_[px, py])
        if on_surface:
            for c, lines in sets:
                for L in lines:
                    top_runs += S.visible_runs(L[:, 0], L[:, 1], np.full(len(L), c))
        got = (f, S.img.copy(), S.zb.copy(), floor_runs, top_runs, sets)
        if cache:
            if len(_SURF) > 32:
                _SURF.clear()
            _SURF[key] = got
    else:
        S.img[...] = got[1]
        S.zb[...] = got[2]
    _, _, _, floor_runs, top_runs, sets = got
    if floor_runs:
        _draw.multi(floor_runs, stroke=t.soft, width=0.7, fill=None, opacity=80)
    if place:
        S.place()
    if top_runs:
        _draw.multi(top_runs, stroke=color or t.ink, width=width, fill=None, opacity=90)
    return sets
