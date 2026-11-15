r"""Differential forms in the plane, drawn as oriented areas, strokes, tiles, bent grids and circulations.

This is the foundation of the manifold pack: the numbers and pictures of 1-forms and 2-forms in the plane that the
other modules build on. It computes oriented areas, Jacobians, Jacobian determinants and the exterior derivative
of a 1-form, and draws signed parallelograms, a 1-form as a field of level strokes, a 2-form as signed tiles, a
grid bent by a smooth map with its fold curve, and a shrinking square whose circulation per area tends to
$d\alpha$. Stokes' theorem, flows and homotopies in the neighbouring modules reuse these pictures and colours.

    mf.oriented_parallelogram(P, v, w)          # filled pos or neg by the sign of the determinant, which it returns
    fan = mf.SignedFan(P, v=(2, 0.5)); sx.add(fan); sx.play(fan.sweep(2 * np.pi))   # w turns, a fan of
                                                # parallelograms stays behind, coloured by sign
    sx.add(fan.graph(P2))                        # the signed area against the angle, traced in a second plot
    mf.covector_strokes(P, alpha)               # a 1-form as short level strokes, denser where it is larger
                                                # (the kernel lines of the form)
    sx.add(mf.FormTiles(P, f))                   # a 2-form as small tiles: colour gives the sign, opacity the size
    g = mf.PullbackGrid(P, F); sx.add(g); sx.play(g.to(1))   # the grid bends from the identity to F; cells shaded
                                                # by the Jacobian determinant, the fold curve drawn bold
    sq = mf.CirculationSquare(P, alpha, (0.5, 0.2)); sx.play(sq.shrink(0.05))   # circulation per area tends to d alpha

Everything is in a :class:`~splinx.draw.Plot`'s data units ($y$ up). A 1-form $\alpha = a\, dx + b\, dy$ is given
as a function ``alpha(x, y)`` returning ``(a, b)``, and a 2-form $f\, dx \wedge dy$ by the function ``f``. Signs use
the math theme's ``pos`` and ``neg`` roles; scaffolding uses ``soft`` and ``grid``. Strokes and tiles are grouped
into a few compound paths per frame."""
from __future__ import annotations

import numpy as np

from ... import draw as _draw
from ...anim.timeline import Animation, Value
from ..sampling import clip_polyline
from ..theme import T

__all__ = ["signed_area", "jacobian", "jacobian_det", "curl2", "oriented_parallelogram", "SignedFan",
           "covector_strokes", "FormTiles", "PullbackGrid", "circulation", "CirculationSquare"]


# ---------------------------------------------------------------- numbers
def signed_area(v, w) -> float:
    r"""The oriented area of the parallelogram spanned by two plane vectors.

    Returns

    $$\det[v\ w] = v^1 w^2 - v^2 w^1 = (dx \wedge dy)(v, w),$$

    positive when $w$ lies counter-clockwise of $v$."""
    return float(v[0] * w[1] - v[1] * w[0])


def jacobian(F, X, Y, h: float = 1e-5):
    r"""The Jacobian matrix of a plane map at the given points, by central differences.

    For $F(x, y) = (u, v)$ it returns the four entries
    $\left(\frac{\partial u}{\partial x}, \frac{\partial u}{\partial y}, \frac{\partial v}{\partial x},
    \frac{\partial v}{\partial y}\right)$ at the points (``X``, ``Y``), each shaped like ``X``."""
    X, Y = np.asarray(X, float), np.asarray(Y, float)
    up, vp = F(X + h, Y)
    um, vm = F(X - h, Y)
    uq, vq = F(X, Y + h)
    un, vn = F(X, Y - h)
    s = 0.5 / h
    return (np.asarray(up) - um) * s, (np.asarray(uq) - un) * s, (np.asarray(vp) - vm) * s, (np.asarray(vq) - vn) * s


def jacobian_det(F, X, Y, h: float = 1e-5) -> np.ndarray:
    r"""The Jacobian determinant of a plane map at the given points.

    Returns $\det DF$ at (``X``, ``Y``), the factor in $F^*(dx \wedge dy) = \det DF \cdot dx \wedge dy$."""
    a, b, c, d = jacobian(F, X, Y, h)
    return a * d - b * c


def curl2(alpha, X, Y, h: float = 1e-5) -> np.ndarray:
    r"""The exterior derivative of a 1-form in the plane, returned as the coefficient of the area form.

    For $\alpha = a\, dx + b\, dy$, given as ``alpha(x, y)`` returning ``(a, b)``,

    $$d\alpha = (\partial_x b - \partial_y a)\, dx \wedge dy,$$

    and the function returns $\partial_x b - \partial_y a$ at (``X``, ``Y``), by central differences."""
    X, Y = np.asarray(X, float), np.asarray(Y, float)
    _, bp = alpha(X + h, Y)
    _, bm = alpha(X - h, Y)
    aq, _ = alpha(X, Y + h)
    an, _ = alpha(X, Y - h)
    return (np.asarray(bp) - bm - (np.asarray(aq) - an)) * (0.5 / h)


def _sign_color(x, t=None):
    t = t or T()
    return t.pos if x >= 0 else t.neg


def _arrow(P, a, b, color, width, head):
    _draw.arrow((float(P.X(a[0])), float(P.Y(a[1]))), (float(P.X(b[0])), float(P.Y(b[1]))), color, width, head)


# ---------------------------------------------------------------- oriented areas
def oriented_parallelogram(P, v, w, origin=(0.0, 0.0), opacity: float = 22, width: float = 1.1,
                           arrows: bool = True, color: str | None = None, v_color: str | None = None,
                           head: float = 6.0) -> float:
    r"""Draw the parallelogram spanned by two vectors, filled by the sign of its oriented area, and return that area.

    The parallelogram on ``v`` and ``w`` at ``origin`` is filled in ``pos`` when $\det[v\ w] > 0$ and in ``neg`` when
    $\det[v\ w] < 0$ (``color`` overrides), with its outline and, with ``arrows``, the two vectors: $v$ in ink
    (``v_color``) and $w$ in the sign's colour. Returns $\det[v\ w]$."""
    o, v, w = np.asarray(origin, float), np.asarray(v, float), np.asarray(w, float)
    det = signed_area(v, w)
    c = color or _sign_color(det)
    quad = P.P(*np.array([o, o + v, o + v + w, o + w]).T)
    if opacity:
        _draw.poly(quad, True, fill=c, stroke=None, opacity=opacity)
    if width:
        _draw.poly(quad, True, fill=None, stroke=c, width=width * 0.6)
    if arrows:
        _arrow(P, o, o + v, v_color or T().ink, width, head)
        _arrow(P, o, o + w, c, width, head)
    return det


class SignedFan:
    r"""A drawing function in which one vector turns against a fixed one, leaving a fan of signed parallelograms.

    A fixed vector ``v`` and a vector $w$ of length ``r`` at angle ``theta`` (a Value, radians, measured from $v$)
    turn about ``origin``. It draws the current parallelogram, filled by the sign of $\det[v\ w]$, faint ghosts of the
    parallelograms passed since ``theta0`` (``ghosts`` per full turn), the arc from $v$ to $w$ and labels.

    ``fan.sweep(to)`` turns $w$; ``fan.area()`` is $\det[v\ w]$ now; ``fan.graph(P2)`` draws the signed area against
    the angle in a second plot."""

    def __init__(self, P, v=(2.0, 0.5), r: float = 1.4, theta0: float = 0.4, origin=(0.0, 0.0), ghosts: int = 16,
                 labels=("$v$", "$w$"), size: float = 11.0, width: float = 1.3, arc: float = 0.45):
        self.P, self.v, self.r = P, np.asarray(v, float), float(r)
        self.o = np.asarray(origin, float)
        self.theta0 = float(theta0)
        self.theta = Value(self.theta0)
        self.ghosts, self.labels, self.size, self.width, self.arc_r = int(ghosts), labels, size, width, arc
        self.__name__ = "SignedFan"

    def sweep(self, to: float, ease=None) -> Animation:
        """Turn the second vector to the angle ``to``, in radians from the first."""
        return self.theta.to(float(to), ease)

    def w(self, theta: float | None = None) -> np.ndarray:
        th = float(self.theta()) if theta is None else float(theta)
        a = np.arctan2(self.v[1], self.v[0]) + th
        return self.r * np.array([np.cos(a), np.sin(a)])

    def area(self, theta: float | None = None) -> float:
        return signed_area(self.v, self.w(theta))

    def __call__(self):
        t = T()
        P, o = self.P, self.o
        th = float(self.theta())
        step = 2 * np.pi / max(self.ghosts, 1)
        lo, hi = sorted((self.theta0, th))
        groups = {t.pos: [], t.neg: []}
        for g in np.arange(lo, hi - 1e-9, step):
            w = self.w(g)
            groups[_sign_color(self.area(g), t)].append(P.P(*np.array([o, o + self.v, o + self.v + w, o + w]).T))
        for c, quads in groups.items():
            if quads:
                _draw.multi(quads, True, fill=c, stroke=None, opacity=6)
                _draw.multi(quads, True, fill=None, stroke=c, width=0.35, opacity=40)
        w = self.w()
        oriented_parallelogram(P, self.v, w, o, opacity=24, width=self.width)
        a0 = np.arctan2(self.v[1], self.v[0])
        s = np.linspace(a0, a0 + th, max(8, int(abs(th) * 24)))
        rr = self.arc_r * min(np.linalg.norm(self.v), self.r)
        _draw.polyline(P.P(o[0] + rr * np.cos(s), o[1] + rr * np.sin(s)), stroke=_sign_color(self.area(), t),
                       width=0.8)
        if self.labels:
            for vec, lab, col in ((self.v, self.labels[0], t.ink), (w, self.labels[1], _sign_color(self.area(), t))):
                if lab:
                    d = vec / (np.linalg.norm(vec) + 1e-12)
                    q = o + vec + d * 0.22 * self.r
                    _draw.tex(lab, float(P.X(q[0])), float(P.Y(q[1])), self.size, col, "center", valign="middle")

    def graph(self, P2, color_axis: str | None = None, width: float = 1.2):
        r"""A drawing function that plots the signed area against the angle in a second plot.

        It traces $\det[v\ w(\theta)]$ against $\theta$ in the plot ``P2``, from ``theta0`` up to the current angle,
        positive parts in ``pos`` and negative parts in ``neg``, with a dot at the current value."""
        def draw():
            t = T()
            th = float(self.theta())
            s = np.linspace(self.theta0, th, max(2, int(abs(th - self.theta0) * 40)))
            a = np.array([self.area(x) for x in s])
            sx_, sy_ = P2.X(s), P2.Y(a)
            sign = a >= 0
            cut = np.flatnonzero(np.diff(sign.astype(int))) + 1
            for part in np.split(np.arange(len(s)), cut):
                if len(part) > 1:
                    k = part if part[-1] + 1 >= len(s) else np.r_[part, part[-1] + 1]
                    _draw.polyline(np.c_[sx_[k], sy_[k]], stroke=t.pos if sign[part[0]] else t.neg, width=width)
            _draw.dot(float(sx_[-1]), float(sy_[-1]), 2.2, t.pos if a[-1] >= 0 else t.neg)
        draw.__name__ = "SignedFan.graph"
        return draw


# ---------------------------------------------------------------- 1-forms and 2-forms
def covector_strokes(P, alpha, n: int = 13, k: int = 3, length: float = 0.55, color: str | None = None,
                     width: float = 0.7, opacity: float = 85, vmax: float | None = None, ticks: bool = False):
    r"""Draw a 1-form on a plot as short level strokes, denser where the form is larger.

    The 1-form $\alpha$ is given as ``alpha(x, y)`` returning $(a, b)$. In each of $n \times n$ cells ($n$ across the
    wider side) up to ``k`` short parallel strokes run along $\ker \alpha$, perpendicular to $(a, b)$, as many as
    $\lvert \alpha \rvert / v_{\max}$ asks for (``vmax``): a stack of level lines, dense where $\alpha$ is large. With
    ``ticks``, a small mark shows the side towards which $\alpha$ increases. Drawn as one compound path."""
    t = T()
    span = max(P.xb - P.xa, P.yb - P.ya)
    cell = span / n
    xs = np.arange(P.xa + cell / 2, P.xb, cell)
    ys = np.arange(P.ya + cell / 2, P.yb, cell)
    X, Y = np.meshgrid(xs, ys)
    a, b = (np.asarray(c, float) * np.ones_like(X) for c in alpha(X, Y))
    mag = np.hypot(a, b)
    vmax = float(vmax or np.nanmax(mag) or 1.0)
    m = np.clip(np.round(k * mag / vmax), 0, k).astype(int)
    segs, marks = [], []
    half = 0.5 * length * cell
    for x, y, aa, bb, mm, g in zip(X.ravel(), Y.ravel(), a.ravel(), b.ravel(), m.ravel(), mag.ravel()):
        if mm <= 0 or not np.isfinite(g) or g == 0:
            continue
        nrm = np.array([aa, bb]) / g
        ker = np.array([-nrm[1], nrm[0]])
        for j in range(mm):
            off = (j - (mm - 1) / 2) * cell * 0.7 / k
            c = np.array([x, y]) + off * nrm
            p, q = c - half * ker, c + half * ker
            segs.append(P.P([p[0], q[0]], [p[1], q[1]]))
        if ticks:
            c = np.array([x, y]) + ((mm - 1) / 2 * cell * 0.7 / k + 0.12 * cell) * nrm
            marks.append(P.P([c[0] - 0.06 * cell * ker[0], c[0] + 0.06 * cell * ker[0]],
                             [c[1] - 0.06 * cell * ker[1], c[1] + 0.06 * cell * ker[1]]))
    if segs:
        _draw.multi(segs, stroke=color or t.ink, width=width, fill=None, opacity=opacity)
    if marks:
        _draw.multi(marks, stroke=color or t.ink, width=width * 1.8, fill=None, opacity=opacity)


class FormTiles:
    r"""A drawing function for a 2-form as small square tiles, coloured by sign and shaded by size.

    The 2-form $f\, dx \wedge dy$ is drawn on the plot ``P`` as tiles, $n$ across the wider side with ``gap`` between
    them as a fraction of a cell: ``pos`` where $f > 0$, ``neg`` where $f < 0$, opacity in ``classes`` steps of
    $\lvert f \rvert / v_{\max}$.

    With ``F``, a map $(x, y) \mapsto (u, v)$, the tiles are carried along

    $$H_s = (1 - s)\, \mathrm{id} + s F$$

    as ``s`` (a Value; ``tiles.to(1)``) goes from 0 to 1, keeping their values: the pushforward picture. Tiles that
    leave the plot are dropped. At most $2 \cdot \mathit{classes}$ compound paths."""

    def __init__(self, P, f, n: int = 22, gap: float = 0.16, vmax: float | None = None, classes: int = 5,
                 F=None, sub: int = 3, max_opacity: float = 85, min_opacity: float = 10):
        self.P, self.f, self.F = P, f, F
        self.s = Value(0.0)
        span = max(P.xb - P.xa, P.yb - P.ya)
        cell = span / n
        xs = np.arange(P.xa + cell / 2, P.xb, cell)
        ys = np.arange(P.ya + cell / 2, P.yb, cell)
        X, Y = np.meshgrid(xs, ys)
        self.cx, self.cy = X.ravel(), Y.ravel()
        vals = np.asarray(f(X, Y), float).ravel() * np.ones(X.size)
        self.vals = vals
        vmax = float(vmax or np.nanmax(np.abs(vals)) or 1.0)
        self.cls = np.clip(np.ceil(np.abs(vals) / vmax * classes), 0, classes).astype(int)
        self.classes, self.max_op, self.min_op = classes, max_opacity, min_opacity
        h = cell * (1 - gap) / 2
        u = np.linspace(-h, h, sub + 1)
        edge = np.r_[np.c_[u, -h + 0 * u], np.c_[h + 0 * u, u], np.c_[u[::-1], h + 0 * u], np.c_[-h + 0 * u, u[::-1]]]
        self.edge = edge
        self.__name__ = "FormTiles"

    def to(self, s: float = 1.0, ease=None) -> Animation:
        return self.s.to(float(s), ease)

    def corners(self, s: float | None = None) -> np.ndarray:
        """The outline points of every tile at stage ``s``, in data units.

        Returns an array (tiles, $k$, 2)."""
        s = float(self.s()) if s is None else float(s)
        Xs = self.cx[:, None] + self.edge[None, :, 0]
        Ys = self.cy[:, None] + self.edge[None, :, 1]
        if self.F is not None and s > 0:
            U, V = self.F(Xs, Ys)
            Xs, Ys = (1 - s) * Xs + s * np.asarray(U), (1 - s) * Ys + s * np.asarray(V)
        return np.stack([Xs, Ys], -1)

    def __call__(self):
        t = T()
        P = self.P
        C = self.corners()
        pts = np.stack([P.X(C[..., 0]), P.Y(C[..., 1])], -1)
        x0, y0, x1, y1 = P.x0, P.y0, P.x0 + P.w, P.y0 + P.h
        inside = ((pts[..., 0] >= x0) & (pts[..., 0] <= x1) & (pts[..., 1] >= y0) & (pts[..., 1] <= y1)).all(1)
        for sign, col in ((1, t.pos), (-1, t.neg)):
            for c in range(1, self.classes + 1):
                sel = inside & (self.cls == c) & ((self.vals > 0) if sign > 0 else (self.vals < 0))
                if sel.any():
                    op = self.min_op + (self.max_op - self.min_op) * c / self.classes
                    _draw.multi(list(pts[sel]), True, fill=col, stroke=None, opacity=op)


class PullbackGrid:
    r"""A drawing function for a square grid bent by a smooth map, with cells shaded by the Jacobian and the fold curve.

    The grid on the plot ``P`` is carried by

    $$H_s = (1 - s)\, \mathrm{id} + s F$$

    as ``s`` (a Value; ``g.to(1)``) goes from 0 to 1. It draws the bent grid lines (``n`` cells across the wider side,
    clipped to the plot), each cell filled by the sign of $\det DH_s$ (``pos`` or ``neg``, opacity growing with
    $\lvert \det DH_s \rvert$), and the fold curve $\det DH_s = 0$ in ink. ``g.det(x, y)`` gives $\det DH_s$ at
    source points now."""

    def __init__(self, P, F, n: int = 12, sub: int = 6, cells: bool = True, fold: bool = True, lines: bool = True,
                 classes: int = 4, vmax: float | None = None, fold_n: int = 64, line_color: str | None = None,
                 width: float = 0.6, window=None):
        self.P, self.F = P, F
        self.s = Value(0.0)
        xa, xb, ya, yb = window or (P.xa, P.xb, P.ya, P.yb)
        self.win = (xa, xb, ya, yb)
        span = max(xb - xa, yb - ya)
        self.nx = max(1, int(round(n * (xb - xa) / span)))
        self.ny = max(1, int(round(n * (yb - ya) / span)))
        self.xs = np.linspace(xa, xb, self.nx + 1)
        self.ys = np.linspace(ya, yb, self.ny + 1)
        self.sub, self.cells, self.fold, self.lines = int(sub), cells, fold, lines
        self.classes, self.vmax, self.fold_n = int(classes), vmax, int(fold_n)
        self.line_color, self.width = line_color, width
        # cell outlines in source coordinates: (cells, 4·sub, 2)
        u = np.linspace(0, 1, self.sub + 1)[:-1]
        side = np.r_[np.c_[u, 0 * u], np.c_[1 + 0 * u, u], np.c_[1 - u, 1 + 0 * u], np.c_[0 * u, 1 - u]]
        dx, dy = np.diff(self.xs)[0], np.diff(self.ys)[0]
        X0, Y0 = np.meshgrid(self.xs[:-1], self.ys[:-1])
        self._cells = np.stack([X0.ravel()[:, None] + side[None, :, 0] * dx,
                                Y0.ravel()[:, None] + side[None, :, 1] * dy], -1)
        self._centres = np.c_[X0.ravel() + dx / 2, Y0.ravel() + dy / 2]
        self.__name__ = "PullbackGrid"

    def to(self, s: float = 1.0, ease=None) -> Animation:
        return self.s.to(float(s), ease)

    def H(self, X, Y, s: float | None = None):
        s = float(self.s()) if s is None else float(s)
        if s == 0:
            return np.asarray(X, float), np.asarray(Y, float)
        U, V = self.F(X, Y)
        return (1 - s) * np.asarray(X, float) + s * np.asarray(U), (1 - s) * np.asarray(Y, float) + s * np.asarray(V)

    def det(self, X, Y, s: float | None = None) -> np.ndarray:
        s = float(self.s()) if s is None else float(s)
        return jacobian_det(lambda x, y: self.H(x, y, s), X, Y)

    def __call__(self):
        t = T()
        P = self.P
        box = (P.x0, P.y0, P.x0 + P.w, P.y0 + P.h)
        s = float(self.s())
        if self.cells:
            C = self._cells
            U, V = self.H(C[..., 0], C[..., 1], s)
            pts = np.stack([P.X(U), P.Y(V)], -1)
            d = self.det(self._centres[:, 0], self._centres[:, 1], s)
            vmax = float(self.vmax or max(np.nanmax(np.abs(d)), 1e-9))
            cls = np.clip(np.ceil(np.abs(d) / vmax * self.classes), 1, self.classes).astype(int)
            ok = np.isfinite(pts).all((1, 2)) & (pts[..., 0] >= box[0] - 0.5).all(1) & \
                (pts[..., 0] <= box[2] + 0.5).all(1) & (pts[..., 1] >= box[1] - 0.5).all(1) & \
                (pts[..., 1] <= box[3] + 0.5).all(1)
            for sign, col in ((1, t.pos), (-1, t.neg)):
                for c in range(1, self.classes + 1):
                    sel = ok & (cls == c) & ((d >= 0) if sign > 0 else (d < 0))
                    if sel.any():
                        _draw.multi(list(pts[sel]), True, fill=col, stroke=None, opacity=8 + 30 * c / self.classes)
        if self.lines:
            m = self.sub * max(self.nx, self.ny) + 1
            runs = []
            for x in self.xs:
                yy = np.linspace(self.ys[0], self.ys[-1], m)
                U, V = self.H(np.full_like(yy, x), yy, s)
                runs += clip_polyline(np.c_[P.X(U), P.Y(V)], box)
            for y in self.ys:
                xx = np.linspace(self.xs[0], self.xs[-1], m)
                U, V = self.H(xx, np.full_like(xx, y), s)
                runs += clip_polyline(np.c_[P.X(U), P.Y(V)], box)
            if runs:
                _draw.multi(runs, stroke=self.line_color or t.soft, width=self.width, fill=None)
        if self.fold and s > 0:
            from ...plot.axes import contour_lines
            xs = np.linspace(self.xs[0], self.xs[-1], self.fold_n)
            ys = np.linspace(self.ys[0], self.ys[-1], self.fold_n)
            X, Y = np.meshgrid(xs, ys)
            D = self.det(X, Y, s)
            if np.nanmin(D) < 0 < np.nanmax(D):
                runs = []
                for line in contour_lines(D, xs, ys, 0.0):
                    L = np.asarray(line, float)
                    U, V = self.H(L[:, 0], L[:, 1], s)
                    runs += clip_polyline(np.c_[P.X(U), P.Y(V)], box)
                if runs:
                    _draw.multi(runs, stroke=t.ink, width=1.6, fill=None)


# ---------------------------------------------------------------- circulation
def _square(c, h, n):
    u = np.linspace(0, 1, n, endpoint=False) + 0.5 / n
    cx, cy = c
    a = h / 2
    pts = np.r_[np.c_[cx - a + h * u, cy - a + 0 * u], np.c_[cx + a + 0 * u, cy - a + h * u],
                np.c_[cx + a - h * u, cy + a + 0 * u], np.c_[cx - a + 0 * u, cy + a - h * u]]
    tang = np.r_[np.tile([1.0, 0.0], (n, 1)), np.tile([0.0, 1.0], (n, 1)), np.tile([-1.0, 0.0], (n, 1)),
                 np.tile([0.0, -1.0], (n, 1))] * (h / n)
    return pts, tang


def circulation(alpha, c, h: float, n: int = 64) -> float:
    r"""The circulation of a 1-form around a small square, traced counter-clockwise.

    Returns $\oint \alpha$ around the square of side ``h`` centred at ``c``, by the midpoint rule with ``n`` points per
    side."""
    pts, tang = _square(c, h, n)
    a, b = alpha(pts[:, 0], pts[:, 1])
    return float(np.sum(np.asarray(a) * tang[:, 0] + np.asarray(b) * tang[:, 1]))


class CirculationSquare:
    r"""A drawing function for a shrinking square whose circulation per area tends to the exterior derivative.

    A square of side ``h`` (a Value) centred at ``c`` is traced counter-clockwise with arrows on its sides and filled
    faintly by the sign of $\oint \alpha$. ``sq.shrink(to)`` changes the side, and ``sq.ratio()`` is
    $\oint \alpha / h^2$ now, which tends to

    $$d\alpha(e_1, e_2) = \partial_x b - \partial_y a$$

    at $c$ as $h \to 0$; that limit is kept in ``sq.limit``."""

    def __init__(self, P, alpha, c, h: float = 1.0, width: float = 1.4, head: float = 6.0):
        self.P, self.alpha, self.c = P, alpha, np.asarray(c, float)
        self.h = Value(float(h))
        self.width, self.head = width, head
        self.limit = float(curl2(alpha, np.array([self.c[0]]), np.array([self.c[1]]))[0])
        self.__name__ = "CirculationSquare"

    def shrink(self, to: float, ease=None) -> Animation:
        return self.h.to(float(to), ease)

    def circulation(self) -> float:
        return circulation(self.alpha, self.c, float(self.h()))

    def ratio(self) -> float:
        h = float(self.h())
        return self.circulation() / (h * h)

    def __call__(self):
        P = self.P
        h = float(self.h())
        col = _sign_color(self.circulation())
        a = h / 2
        cx, cy = self.c
        quad = P.P([cx - a, cx + a, cx + a, cx - a], [cy - a, cy - a, cy + a, cy + a])
        _draw.poly(quad, True, fill=col, stroke=None, opacity=14)
        _draw.poly(quad, True, fill=None, stroke=col, width=self.width)
        hd = min(self.head, 0.35 * float(P.X(cx + a) - P.X(cx - a)))
        if hd > 1.2:
            for p, q in (((cx - 0.15 * h, cy - a), (cx + 0.15 * h, cy - a)), ((cx + a, cy - 0.15 * h), (cx + a, cy + 0.15 * h)),
                         ((cx + 0.15 * h, cy + a), (cx - 0.15 * h, cy + a)), ((cx - a, cy + 0.15 * h), (cx - a, cy - 0.15 * h))):
                _arrow(P, np.array(p), np.array(q), col, 0.01, hd)
