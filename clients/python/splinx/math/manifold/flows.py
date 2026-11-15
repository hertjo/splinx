r"""Flows of planar vector fields and the way they drag points and 2-forms along.

The Lie derivative measures how a form changes when a flow carries it along. This module integrates the flow of
a planar vector field (precomputed once, then looked up per frame) and draws a 2-form as tiles that the flow
drags, so that tiles visibly grow where the field spreads out and shrink where it converges. For the area form
this is the identity

$$L_X (dx \wedge dy) = (\operatorname{div} X)\, dx \wedge dy.$$

The tiles use the same sign colours as the 2-forms of :mod:`splinx.math.manifold.forms`; homotopies and the
Cartan formula are drawn in :mod:`splinx.math.manifold.homotopy`.

    pts = mf.flow_map(field, X0, t=1.0, steps=60)       # rk4: (n, 2) positions after time t
    paths = mf.flow_paths2(field, X0, T=1.0, steps=60)  # (steps + 1, n, 2), every step
    drag = mf.FormTransport(P, field, f, n=12, T=1.5); sx.add(drag); sx.play(drag.run(1.5))
    drag.areas() / drag.area0                            # each tile's area ratio: the Jacobian of the flow

``field(x, y)`` returns ``(u, v)`` and takes arrays; a time-dependent field is ``field(x, y, t)`` with
``time_dependent=True``."""
from __future__ import annotations

import numpy as np

from ... import draw as _draw
from ...anim.timeline import Animation, Value
from ..theme import T

__all__ = ["flow_map", "flow_paths2", "FormTransport", "divergence2"]


def _f(field, X, t, td):
    u, v = field(X[..., 0], X[..., 1], t) if td else field(X[..., 0], X[..., 1])
    return np.stack(np.broadcast_arrays(np.asarray(u, float), np.asarray(v, float)), -1)


def flow_paths2(field, X0, T: float = 1.0, steps: int = 60, t0: float = 0.0, time_dependent: bool = False):
    r"""The positions of points at every step of the flow of a planar field, by the classical Runge–Kutta method.

    The points ``X0`` $(n, 2)$ are carried by the flow of ``field`` and recorded at the times
    $t_0 + k\, T / \mathit{steps}$ for $k = 0, \dots, \mathit{steps}$. Returns an array $(\mathit{steps} + 1, n, 2)$."""
    X = np.array(X0, float).reshape(-1, 2)
    h = float(T) / steps
    out = np.empty((steps + 1,) + X.shape)
    out[0] = X
    t = float(t0)
    for k in range(steps):
        k1 = _f(field, X, t, time_dependent)
        k2 = _f(field, X + 0.5 * h * k1, t + 0.5 * h, time_dependent)
        k3 = _f(field, X + 0.5 * h * k2, t + 0.5 * h, time_dependent)
        k4 = _f(field, X + h * k3, t + h, time_dependent)
        X = X + h / 6 * (k1 + 2 * k2 + 2 * k3 + k4)
        t += h
        out[k + 1] = X
    return out


def flow_map(field, X0, t: float = 1.0, steps: int = 60, time_dependent: bool = False):
    r"""Apply the flow of a planar field for a given time to an array of points.

    Returns $\varphi_t(X_0)$ with the shape of ``X0`` $(\dots, 2)$, integrated in ``steps`` Runge–Kutta steps."""
    X0 = np.asarray(X0, float)
    return flow_paths2(field, X0, t, steps, time_dependent=time_dependent)[-1].reshape(X0.shape)


def divergence2(field, X, Y, h: float = 1e-5):
    r"""The divergence of a planar vector field at the given points, by central differences.

    For a field $X = (u, v)$ it returns

    $$\operatorname{div} X = \partial_x u + \partial_y v$$

    at the points (``X``, ``Y``), with step ``h``."""
    X, Y = np.asarray(X, float), np.asarray(Y, float)
    return ((np.asarray(field(X + h, Y)[0]) - field(X - h, Y)[0])
            + (np.asarray(field(X, Y + h)[1]) - field(X, Y - h)[1])) / (2 * h)


class FormTransport:
    r"""A drawing function for a 2-form drawn as square tiles that the flow of a vector field drags along.

    The form $\omega = f\, dx \wedge dy$ is drawn as square tiles, ``n`` across the plot's wider side with ``gap``
    between them. The tile around $p$ is carried to $\varphi_t(\text{tile})$ and keeps its colour (the sign of $f$) and
    its opacity ($\lvert f(p) \rvert$), so its $\omega$-content is the pushed-forward amount and its area is
    $\det D\varphi_t$ times its old area.

    ``time`` (a Value; :meth:`run`) goes from 0 to ``T``; the flow is precomputed in ``steps``. ``areas()`` gives the
    tiles' areas now and ``area0`` those at time 0; the logarithmic rate of change of a tile's area at time 0 is
    $\operatorname{div} X$ at the tile."""

    def __init__(self, P, field, f=None, n: int = 12, T: float = 1.5, steps: int = 90, gap: float = 0.18,
                 sub: int = 3, classes: int = 5, window=None):
        self.P, self.field = P, field
        xa, xb, ya, yb = window or (P.xa, P.xb, P.ya, P.yb)
        span = max(xb - xa, yb - ya)
        cell = span / n
        xs = np.arange(xa + cell / 2, xb, cell)
        ys = np.arange(ya + cell / 2, yb, cell)
        X, Y = np.meshgrid(xs, ys)
        self.cx, self.cy = X.ravel(), Y.ravel()
        h = cell * (1 - gap) / 2
        u = np.linspace(-h, h, sub + 1)[:-1]
        edge = np.r_[np.c_[u, -h + 0 * u], np.c_[h + 0 * u, u], np.c_[-u, h + 0 * u], np.c_[-h + 0 * u, -u]]
        self.k = len(edge)
        pts = np.stack([self.cx[:, None] + edge[None, :, 0], self.cy[:, None] + edge[None, :, 1]], -1)
        self.T, self.steps = float(T), int(steps)
        self.paths = flow_paths2(field, pts.reshape(-1, 2), self.T, self.steps).reshape(self.steps + 1, len(self.cx),
                                                                                       self.k, 2)
        vals = np.ones_like(self.cx) if f is None else np.asarray(f(self.cx, self.cy), float) * np.ones_like(self.cx)
        self.vals = vals
        vmax = float(max(np.abs(vals).max(), 1e-12))
        self.cls = np.clip(np.ceil(np.abs(vals) / vmax * classes), 1, classes).astype(int)
        self.classes = classes
        self.time = Value(0.0)
        self.area0 = self._area(self.paths[0])
        self.__name__ = "FormTransport"

    def run(self, to: float | None = None, ease="linear") -> Animation:
        return self.time.to(self.T if to is None else float(to), ease)

    @staticmethod
    def _area(Q):
        x, y = Q[..., 0], Q[..., 1]
        return 0.5 * np.sum(x * np.roll(y, -1, -1) - np.roll(x, -1, -1) * y, -1)

    def corners(self, time: float | None = None):
        s = (float(self.time()) if time is None else float(time)) / self.T * self.steps
        k = int(np.clip(np.floor(s), 0, self.steps))
        if k >= self.steps:
            return self.paths[-1]
        u = s - k
        return self.paths[k] + u * (self.paths[k + 1] - self.paths[k])

    def areas(self, time: float | None = None):
        return self._area(self.corners(time))

    def __call__(self):
        t = T()
        P = self.P
        C = self.corners()
        pts = np.stack([P.X(C[..., 0]), P.Y(C[..., 1])], -1)
        box = (P.x0, P.y0, P.x0 + P.w, P.y0 + P.h)
        inside = ((pts[..., 0] >= box[0]) & (pts[..., 0] <= box[2]) & (pts[..., 1] >= box[1])
                  & (pts[..., 1] <= box[3])).all(1)
        for sign, col in ((1, t.pos), (-1, t.neg)):
            for c in range(1, self.classes + 1):
                sel = inside & (self.cls == c) & ((self.vals >= 0) if sign > 0 else (self.vals < 0))
                if sel.any():
                    _draw.multi(list(pts[sel]), True, fill=col, stroke=None, opacity=12 + 70 * c / self.classes)
