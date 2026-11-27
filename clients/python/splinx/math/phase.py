r"""Phase portraits of planar systems, with fixed points found and classified, nullclines and separatrices.

A planar system $\dot x = u(x, y)$, $\dot y = v(x, y)$ is understood from its phase portrait: the flow's stream
lines, the nullclines where $u = 0$ (the flow is vertical) and $v = 0$ (horizontal), the fixed points where both
vanish, and the kind of each. Near a fixed point the flow behaves like its linearisation, so the eigenvalues of the
Jacobian $J$ there classify it: a saddle when $\det J < 0$, else a node or a spiral by the sign of
$(\operatorname{tr} J)^2 - 4 \det J$, stable when $\operatorname{tr} J < 0$. The stable and unstable curves of a
saddle (its separatrices) divide the plane into regions of different fate.

    f = lambda x, y: (y, -0.25 * y - np.sin(x))          # the damped pendulum: (θ, ω) → (θ', ω')
    for fp in sm.fixed_points(f, ((-7, 7), (-3, 3))):    # Newton from a grid of seeds, then classified
        print(fp.x, fp.y, fp.kind, fp.stable, fp.eigenvalues)
    sm.phase_portrait(P, f, starts=[(0.5, 2.3), (-4, 2.5)], t=40)   # stream lines, nullclines, points, paths
    xs, ys = sm.nullclines(f, ((-7, 7), (-3, 3)))       # polylines where u = 0 and where v = 0

Fixed points are marked filled when stable, open when not; a saddle is an open ring with a cross, a centre of the
linearisation a ring with a dot. Trajectories are integrated by fourth-order Runge–Kutta
(:func:`~splinx.math.multivar.flow_paths`).
"""
from __future__ import annotations

from dataclasses import dataclass, field as _field

import numpy as np

from .. import draw as _draw
from .theme import math_theme

__all__ = ["FixedPoint", "classify", "jacobian2", "fixed_points", "nullclines", "separatrices", "phase_portrait",
           "fixed_point_mark"]


@dataclass
class FixedPoint:
    """A fixed point of a planar system and its linearisation.

    ``kind`` is ``"saddle"``, ``"node"``, ``"spiral"``, ``"centre"``, ``"star"`` (a node with equal eigenvalues and
    every direction an eigendirection), ``"degenerate node"`` (equal eigenvalues, one eigendirection) or
    ``"non-isolated"`` ($\\det J = 0$); ``stable`` is True (every eigenvalue's real part negative), False (some
    positive) or None (a centre, a non-isolated point). ``eigenvectors`` are the columns, real for real eigenvalues."""

    x: float
    y: float
    J: np.ndarray
    eigenvalues: np.ndarray
    eigenvectors: np.ndarray
    kind: str
    stable: bool | None
    trace: float = 0.0
    det: float = 0.0
    extra: dict = _field(default_factory=dict)

    @property
    def name(self) -> str:
        """``"stable spiral"``, ``"saddle"``, ``"unstable node"``…"""
        if self.kind in ("saddle", "centre", "non-isolated"):
            return self.kind
        return ("stable " if self.stable else "unstable ") + self.kind

    @property
    def xy(self) -> np.ndarray:
        return np.array([self.x, self.y])


def classify(J, tol: float = 1e-9) -> tuple[str, bool | None]:
    r"""The kind of a fixed point whose Jacobian is the 2×2 matrix ``J``, and whether it is stable.

    By the trace $\tau$ and determinant $\Delta$: $\Delta < 0$ a saddle; $\Delta > 0$ and $\tau^2 > 4\Delta$ a node,
    $\tau^2 < 4\Delta$ a spiral ($\tau = 0$: a centre), $\tau^2 = 4\Delta$ a star or degenerate node; stable when
    $\tau < 0$. ``tol`` is relative to the size of $J$. Returns ``(kind, stable)`` as :class:`FixedPoint` has them."""
    J = np.asarray(J, float).reshape(2, 2)
    s = max(float(np.abs(J).max()), 1e-300)
    tr, det = float(np.trace(J)), float(np.linalg.det(J))
    disc = tr * tr - 4 * det
    if abs(det) <= tol * s * s:
        return "non-isolated", None
    if det < 0:
        return "saddle", False
    stable = None if abs(tr) <= tol * s else tr < 0
    if abs(disc) <= tol * s * s * 4:
        off = abs(J[0, 1]) + abs(J[1, 0]) + abs(J[0, 0] - J[1, 1])
        return ("star" if off <= tol * s * 4 else "degenerate node"), stable
    if disc > 0:
        return "node", stable
    return ("centre", None) if stable is None else ("spiral", stable)


def jacobian2(f, x: float, y: float, h: float = 1e-6) -> np.ndarray:
    """The Jacobian of ``f(x, y) = (u, v)`` at a point by central differences (step ``h`` times the point's size)."""
    hx, hy = h * max(1.0, abs(x)), h * max(1.0, abs(y))
    ux1, vx1 = f(x + hx, y)
    ux0, vx0 = f(x - hx, y)
    uy1, vy1 = f(x, y + hy)
    uy0, vy0 = f(x, y - hy)
    return np.array([[(ux1 - ux0) / (2 * hx), (uy1 - uy0) / (2 * hy)],
                     [(vx1 - vx0) / (2 * hx), (vy1 - vy0) / (2 * hy)]], float)


def _box(box):
    if hasattr(box, "xa"):
        return (float(box.xa), float(box.xb)), (float(box.ya), float(box.yb))
    (a, b), (c, d) = box
    return (float(a), float(b)), (float(c), float(d))


def _vec(f, X, Y):
    with np.errstate(all="ignore"):
        u, v = f(X, Y)
    return np.broadcast_to(np.asarray(u, float), np.shape(X)), np.broadcast_to(np.asarray(v, float), np.shape(X))


def fixed_points(f, box, n: int = 24, jac=None, tol: float = 1e-10, iters: int = 60) -> list[FixedPoint]:
    r"""The fixed points of $\dot x = u$, $\dot y = v$ in ``box``, found by Newton's method and classified.

    ``f(x, y)`` returns ``(u, v)`` (numpy arrays in and out); ``box`` is ((x0, x1), (y0, y1)) or a plot (its
    window). Newton runs from an ``n`` × ``n`` grid of seeds, all at once, with the Jacobian ``jac(x, y)`` (2×2) or
    by central differences; it keeps points where $|f| <$ ``tol`` that lie in the box, one per point (closer than
    $10^{-6}$ of the box: the same), ordered by x then y. Each is a :class:`FixedPoint`."""
    (x0, x1), (y0, y1) = _box(box)
    size = max(x1 - x0, y1 - y0)
    gx, gy = np.meshgrid(np.linspace(x0, x1, n), np.linspace(y0, y1, n))
    Z = np.c_[gx.ravel(), gy.ravel()]
    hx, hy = 1e-6 * max(1.0, abs(x0), abs(x1)), 1e-6 * max(1.0, abs(y0), abs(y1))
    for _ in range(iters):
        x, y = Z[:, 0], Z[:, 1]
        u, v = _vec(f, x, y)
        if jac is None:
            ux, vx = _vec(f, x + hx, y)
            uxm, vxm = _vec(f, x - hx, y)
            uy, vy = _vec(f, x, y + hy)
            uym, vym = _vec(f, x, y - hy)
            a, b = (ux - uxm) / (2 * hx), (uy - uym) / (2 * hy)
            c, d = (vx - vxm) / (2 * hx), (vy - vym) / (2 * hy)
        else:
            Js = np.array([np.asarray(jac(px, py), float) for px, py in Z])
            a, b, c, d = Js[:, 0, 0], Js[:, 0, 1], Js[:, 1, 0], Js[:, 1, 1]
        det = a * d - b * c
        with np.errstate(all="ignore"):
            dx = (d * u - b * v) / det
            dy = (-c * u + a * v) / det
        step = np.c_[dx, dy]
        ok = np.isfinite(step).all(1)
        # damped: never more than a tenth of the box at once, so a seed does not leap into another basin
        norm = np.hypot(step[:, 0], step[:, 1])
        k = np.where(norm > 0.1 * size, 0.1 * size / np.maximum(norm, 1e-300), 1.0)
        Z = np.where(ok[:, None], Z - step * k[:, None], Z)
        if np.nanmax(np.where(ok, norm, 0.0)) < tol * size:
            break
    u, v = _vec(f, Z[:, 0], Z[:, 1])
    res = np.hypot(u, v)
    keep = np.isfinite(res) & (res < max(tol, 1e-12) * max(1.0, size) * 1e3)
    keep &= (Z[:, 0] >= x0 - 1e-9 * size) & (Z[:, 0] <= x1 + 1e-9 * size)
    keep &= (Z[:, 1] >= y0 - 1e-9 * size) & (Z[:, 1] <= y1 + 1e-9 * size)
    found: list = []
    for p in Z[keep][np.argsort(res[keep])]:
        if all(np.hypot(*(p - q)) > 1e-6 * size for q in found):
            found.append(p)
    found.sort(key=lambda p: (round(p[0] / size, 7), round(p[1] / size, 7)))
    out = []
    for px, py in found:
        J = np.asarray(jac(px, py), float) if jac is not None else jacobian2(f, px, py)
        w, V = np.linalg.eig(J)
        if np.all(np.abs(w.imag) < 1e-12):
            w, V = w.real, V.real
            o = np.argsort(w)
            w, V = w[o], V[:, o]
        kind, stable = classify(J)
        out.append(FixedPoint(float(px), float(py), J, w, V, kind, stable, float(np.trace(J)), float(np.linalg.det(J))))
    return out


def nullclines(f, box, n: int = 200) -> tuple[list, list]:
    r"""The nullclines of ``f(x, y) = (u, v)`` in ``box``: polylines (k, 2) in data units where $u = 0$, and where
    $v = 0$, by marching squares on an ``n`` × ``n`` grid. Crossings through a pole (a sign change by way of
    infinity, as $\tan$) are left out."""
    from ..plot.axes import contour_lines
    (x0, x1), (y0, y1) = _box(box)
    xs, ys = np.linspace(x0, x1, n), np.linspace(y0, y1, n)
    X, Y = np.meshgrid(xs, ys)
    U, V = _vec(f, X, Y)
    out = []
    for F, k in ((U, 0), (V, 1)):
        F = np.array(F, float)
        lines = []
        big = np.nanpercentile(np.abs(F[np.isfinite(F)]), 99) if np.isfinite(F).any() else 1.0
        for L in contour_lines(np.where(np.isfinite(F), F, np.nan_to_num(F, nan=0.0)), xs, ys, 0.0):
            if len(L) < 2:
                continue
            # a pole: the field is huge on either side of the "crossing"
            mid = L[len(L) // 2]
            val = _vec(f, np.array([mid[0]]), np.array([mid[1]]))[k][0]
            if np.isfinite(val) and abs(val) <= max(big, 1e-12) * 0.5:
                lines.append(L)
        out.append(lines)
    return out[0], out[1]


def separatrices(f, fp: FixedPoint, box=None, t: float = 20.0, dt: float = 0.01, eps: float = 1e-4) -> dict:
    r"""The four branches of a saddle's stable and unstable curves, traced from it.

    Each starts ``eps`` (times the box's size) off ``fp`` along an eigenvector and follows the flow for ``t`` time
    units: forwards along the unstable eigenvector, backwards along the stable one. Returns
    ``{"stable": [path, path], "unstable": [path, path]}``, paths (k, 2) stopped where they leave ``box`` (default
    unbounded). A point that is not a saddle has none (empty lists)."""
    from .multivar import flow_paths
    out = {"stable": [], "unstable": []}
    if fp.kind != "saddle":
        return out
    size = 1.0 if box is None else max(np.ptp(_box(box)[0]), np.ptp(_box(box)[1]))
    steps = max(2, int(round(t / dt)))
    for k, branch in ((0, "stable"), (1, "unstable")):
        vec = np.asarray(fp.eigenvectors[:, k], float)
        vec = vec / np.hypot(*vec)
        sign = -1.0 if branch == "stable" else 1.0
        g = (lambda x, y: tuple(-np.asarray(c) for c in f(x, y))) if sign < 0 else f
        for s in (1.0, -1.0):
            start = fp.xy + s * eps * size * vec
            path = flow_paths(g, [start], dt=dt, steps=steps)[:, 0]
            path = np.vstack([fp.xy, path])
            if box is not None:
                (x0, x1), (y0, y1) = _box(box)
                pad = 0.02 * size
                inside = (path[:, 0] >= x0 - pad) & (path[:, 0] <= x1 + pad) & (path[:, 1] >= y0 - pad) & (path[:, 1] <= y1 + pad)
                cut = np.flatnonzero(~inside)
                if len(cut):
                    path = path[:cut[0] + 1]
            out[branch].append(path)
    return out


def phase_portrait(P, f, density: float = 1.2, starts=None, t: float = 20.0, dt: float = 0.02, arrows=0, arrow=None,
                   cap=None,
                   nullclines: bool = True, separatrices: bool = True, points: bool = True, n: int = 24, jac=None,
                   stream=None, null_u=None, null_v=None, sep=None, ink=None, colors=None, w: float = 1.4,
                   r: float = 3.2, bg=None, live: bool = False, **params) -> dict:
    r"""Draw the phase portrait of ``f(x, y) = (u, v)`` on the plot ``P``: stream lines, nullclines, separatrices,
    classified fixed points and trajectories.

    ``density`` spaces the stream lines (0: none); ``arrows`` puts an arrow at every point of an ``arrows`` ×
    ``arrows`` (or ``(nx, ny)``) grid inside the window, in ``arrow`` (default the stream lines' colour), lengths
    compressed below ``cap`` pt (0: none). ``starts`` [(x, y), …] are trajectories followed for ``t`` time
    units in steps of ``dt``, in ``colors`` (one each, in turn; default the theme's sky and violet), with a dot at
    each start.
    ``nullclines``, ``separatrices`` and ``points`` turn those layers on or off; ``n`` and ``jac`` go to
    :func:`fixed_points`. Colours: ``stream`` the stream lines, ``null_u`` / ``null_v`` the nullclines (dashed),
    ``sep`` the separatrices, ``ink`` the fixed points, ``bg`` the hole of an open ring (default the theme's).
    Returns ``{"points": [FixedPoint], "nullclines": (u0, v0), "separatrices": [dict], "paths": (k, m, 2)}``.

    ``live=True`` with ``f`` as text (``"[y, -sin(x) - damping*y]"``, parameters by keyword) places the app's native
    Vector Field effect instead (:func:`~splinx.math.live.vector_field`): the same pieces, worked out every frame,
    every parameter a Timeline track; it returns the :class:`~splinx.math.live.LiveField`."""
    if live:
        if not isinstance(f, (str, tuple, list)):
            raise TypeError("phase_portrait(live=True) takes f as text, e.g. \"[y, -sin(x) - 0.25*y]\"")
        from .live import vector_field
        opts = dict(nullclines=nullclines, separatrices=separatrices, points=points, line_width=w, **params)
        if starts is not None and len(starts):
            opts["trajectories"] = [(float(a), float(b)) for a, b in starts]
            opts["duration"] = t
        if arrows:
            opts["quiver"] = True
        return vector_field(P, f, **opts)
    from .multivar import flow_paths
    th = math_theme()
    stream, ink, bg = stream or th.major, ink or th.ink, bg or th.bg
    null_u, null_v, sep = null_u or th.sky, null_v or th.violet, sep or th.ink
    from .sampling import clip_polyline
    box = _box(P)
    clip = (box[0][0], box[1][0], box[0][1], box[1][1])
    out = {"points": [], "nullclines": ([], []), "separatrices": [], "paths": None}
    if density:
        P.streamlines(f, density=density, col=stream, w=0.7 * w / 1.4, opacity=70)
    if arrows:
        nx, ny = (arrows, arrows) if np.isscalar(arrows) else arrows
        X, Y = np.meshgrid(np.linspace(*box[0], int(nx) + 2)[1:-1], np.linspace(*box[1], int(ny) + 2)[1:-1])
        U, V = _vec(f, X, Y)
        P.quiver(X, Y, U, V, col=arrow or stream, compress="tanh", cap=cap)
    if nullclines:
        nu, nv = _nullclines(f, box)
        out["nullclines"] = (nu, nv)
        for lines, col in ((nu, null_u), (nv, null_v)):
            if lines:
                _draw.multi([P.P(L[:, 0], L[:, 1]) for L in lines], stroke=col, width=0.8 * w, dash=[4, 3])
    fps = fixed_points(f, box, n=n, jac=jac) if (points or separatrices) else []
    out["points"] = fps
    if separatrices:
        for fp in fps:
            sp = _separatrices(f, fp, box, t=t)
            out["separatrices"].append(sp)
            runs = [run for path in sp["stable"] + sp["unstable"] for run in clip_polyline(path, clip)]
            if runs:
                _draw.multi([P.P(q[:, 0], q[:, 1]) for q in runs], stroke=sep, width=0.8 * w)
    if starts is not None and len(starts):
        steps = max(2, int(round(t / dt)))
        paths = flow_paths(f, np.asarray(starts, float), dt=dt, steps=steps)
        out["paths"] = paths
        cols = colors or [th.sky, th.violet]
        for i in range(paths.shape[1]):
            col = cols[i % len(cols)]
            q = paths[:, i]
            q = q[np.all(np.isfinite(q), 1)]
            runs = clip_polyline(q, clip)
            if runs:   # inside the window only
                _draw.multi([P.P(run[:, 0], run[:, 1]) for run in runs], stroke=col, width=w * 1.15)
            if clip[0] <= q[0, 0] <= clip[2] and clip[1] <= q[0, 1] <= clip[3]:
                _draw.circle(float(P.X(q[0, 0])), float(P.Y(q[0, 1])), r * 0.6, fill=col, stroke=None)
    if points:
        for fp in fps:
            fixed_point_mark(float(P.X(fp.x)), float(P.Y(fp.y)), fp, r=r, ink=ink, bg=bg)
    return out


_nullclines, _separatrices = nullclines, separatrices


def fixed_point_mark(x: float, y: float, fp: FixedPoint, r: float = 3.2, ink=None, bg=None):
    """The mark of a fixed point at page point (x, y): filled when stable, an open ring when not, a ring with a cross
    for a saddle, a ring with a dot for a centre."""
    th = math_theme()
    ink, bg = ink or th.ink, bg or th.bg
    if fp.stable:
        _draw.circle(x, y, r, fill=ink, stroke=None)
        return
    _draw.circle(x, y, r, fill=bg, stroke=ink, width=max(0.8, r * 0.3))
    if fp.kind == "saddle":
        k = r * 0.5
        _draw.multi([[(x - k, y - k), (x + k, y + k)], [(x - k, y + k), (x + k, y - k)]], stroke=ink,
                    width=max(0.6, r * 0.22))
    elif fp.stable is None:
        _draw.circle(x, y, r * 0.35, fill=ink, stroke=None)
