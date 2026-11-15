r"""Conformal maps of the plane, shown as a grid bent by a complex function and cut cleanly at poles and branch cuts.

A complex function is easiest to read through what it does to a square grid: lines stay at right angles wherever
the map is conformal, and the angles open up at critical points. This module draws that grid on a
:class:`~splinx.draw.Plot`, clipped to the window, with right-angle marks that stay square wherever
$f'(z) \ne 0$, and animates one map turning into another. It pairs with :mod:`~splinx.math.domain` (domain
colouring), :mod:`~splinx.math.sphere` (the Riemann sphere and Möbius maps) and :mod:`~splinx.math.contour`.

    P = sx.Plot(0, 0, 480, 270, (-2.4, 2.4), (-1.35, 1.35))
    G = sm.ConformalGrid(P, marks=[0, 0.5 + 0.5j])     # vertical lines (sky) and horizontal lines (violet), both axes
    sx.add(G)
    sx.play(G.to(lambda z: z**2, path=sm.power_path(2)))   # through the powers: the angle at 0 opens to 180 degrees
    sx.play(G.to(lambda z: 1 / z))                          # a straight-line homotopy from the square to 1/z
    sx.play(sm.ApplyConformal(G, np.exp))                   # compose: exp of what is there
    sm.critical_points(lambda z: z + 1 / z, (-2, -2, 2, 2))  # [-1, 1]

Every move is sampled once, when first drawn: each grid line is split where its image (at either end of the move,
or along a custom path at a few moments) strays more than ``tol`` pt from the chord. A frame then only blends the
two images (or evaluates the path) and clips, in numpy. A line is cut where its image leaves every bound (a pole)
and where one tiny step of it jumps across the window (a branch cut: a gap that stays when the step is split
again). Functions take numpy arrays of complex numbers.
"""
from __future__ import annotations

import numpy as np

from .. import draw as _draw
from ..anim.timeline import Animation, Value, Warp, _Captured
from .sampling import clip_segments
from .theme import T

__all__ = ["ConformalGrid", "ApplyConformal", "power_path", "critical_points", "cderiv"]


# ---------------------------------------------------------------- numerics
def _ev(f, z):
    if f is None:
        return np.asarray(z, complex)
    with np.errstate(all="ignore"):
        w = np.asarray(f(z), complex)
    if w.shape != np.shape(z):
        w = np.broadcast_to(w, np.shape(z)).astype(complex)
    return w


def cderiv(f, z, h: float = 1e-5):
    """Compute the complex derivative of a holomorphic function by a central difference.

    Returns $f'(z)$; for holomorphic $f$ it is the same in every direction. ``z`` is a number or an array."""
    z = np.asarray(z, complex)
    hh = h * np.maximum(1.0, np.abs(z))
    return (_ev(f, z + hh) - _ev(f, z - hh)) / (2 * hh)


def critical_points(f, box, n: int = 14, tol: float = 1e-7) -> np.ndarray:
    r"""Find the critical points of a complex function inside a box, where its derivative vanishes.

    Returns the zeros of $f'$ inside ``box`` (x0, y0, x1, y1): Newton's method on $f'$ from an $n \times n$ grid of
    seeds ($f'$ and $f''$ by central differences), merged and sorted by real then imaginary part."""
    x0, y0, x1, y1 = box
    X, Y = np.meshgrid(np.linspace(x0, x1, n), np.linspace(y0, y1, n))
    z = (X + 1j * Y).ravel()
    span = max(x1 - x0, y1 - y0)
    h = 1e-4 * span
    for _ in range(80):
        fp, fm, f0 = _ev(f, z + h), _ev(f, z - h), _ev(f, z)
        d1 = (fp - fm) / (2 * h)
        d2 = (fp - 2 * f0 + fm) / (h * h)
        with np.errstate(all="ignore"):
            step = np.where(np.abs(d2) > 1e-300, d1 / d2, 0)
        step = np.where(np.isfinite(step), step, 0)
        z = z - np.clip(np.abs(step), 0, span) * np.exp(1j * np.angle(step))
    d1 = cderiv(f, z, 1e-6)
    scale = np.maximum(1.0, np.abs(_ev(f, z)))
    ok = np.isfinite(z) & (np.abs(d1) < 1e-4 * scale) & (z.real >= x0 - 1e-9) & (z.real <= x1 + 1e-9) \
        & (z.imag >= y0 - 1e-9) & (z.imag <= y1 + 1e-9)
    out: list = []
    for c in z[ok]:
        if all(abs(c - o) > 1e-3 * span for o in out):
            out.append(c)
    out = np.array(sorted(out, key=lambda c: (round(c.real, 6), round(c.imag, 6))), complex)
    return np.where(np.abs(out.imag) < 1e-7 * span, out.real + 0j, out) if len(out) else out


def power_path(k: float):
    r"""A path through the powers of $z$ that opens angles at 0 evenly, for animating a grid to $z^k$.

    The path is

    $$z \mapsto z^{1 + (k - 1)u}, \qquad 0 \le u \le 1$$

    (principal branch), for ``G.to(lambda z: z**k, path=power_path(k))``: angles at 0 grow evenly by the factor $k$,
    whereas a straight-line blend keeps them right until the very end. Away from the integer powers the plane fans
    open along the negative real axis (the branch cut of the power)."""
    def h(z, u):
        with np.errstate(all="ignore"):
            return np.where(z == 0, 0j, np.exp((1 + (k - 1) * u) * np.log(np.where(z == 0, 1, z))))
    return h


# ---------------------------------------------------------------- source curves and moves
class _Curves:
    r"""Polylines in the source plane (data units), each a curve $s \in [2c, 2c + 1]$ ($c$ its index) for refinement."""

    def __init__(self, polylines, cls):
        S, Zr, Zi = [], [], []
        for c, p in enumerate(polylines):
            p = np.asarray(p, complex)
            L = np.r_[0.0, np.cumsum(np.abs(np.diff(p)))]
            s = L / L[-1] if L[-1] > 0 else np.linspace(0, 1, len(p))
            S.append(2 * c + s)
            Zr.append(p.real)
            Zi.append(p.imag)
        self.S, self.Zr, self.Zi = np.concatenate(S), np.concatenate(Zr), np.concatenate(Zi)
        self.n = len(polylines)
        self.cls = np.asarray(cls)
        self.knots = S

    def z(self, s):
        return np.interp(s, self.S, self.Zr) + 1j * np.interp(s, self.S, self.Zi)


class _Frame:
    """A plot's data → pt and the window's box, with the bounds that count as "off to infinity"."""

    def __init__(self, P):
        self.P = P
        self.kx = P.w / (P.xb - P.xa)
        self.ky = -P.h / (P.yb - P.ya)
        self.ox = P.x0 - P.xa * self.kx
        self.oy = P.y0 + P.h - P.ya * self.ky
        self.box = (P.x0, P.y0, P.x0 + P.w, P.y0 + P.h)
        self.span = max(P.xb - P.xa, P.yb - P.ya)
        self.big = 1e3 * self.span + max(abs(P.xa), abs(P.xb), abs(P.ya), abs(P.yb))
        self.jump = 6.0  # pt: a longer step is looked into (a jump or just a long straight piece)

    def pt(self, w):
        w = np.asarray(w, complex)
        return np.stack([self.ox + self.kx * w.real, self.oy + self.ky * w.imag], -1)

    def bad(self, w):
        return ~np.isfinite(w) | (np.abs(w) > self.big)


class _Move:
    """One move of a grid: from the stage ``fa`` to ``fb`` (functions of the source point) by a straight-line
    blend, or along ``path(base(z), u)`` (``base`` the stage it starts from, applied first)."""

    def __init__(self, fa, fb, path=None, base=None):
        self.fa, self.fb, self.path, self.base = fa, fb, path, base
        self._s = None

    def map(self, z, u):
        if self.path is not None:
            return _ev(lambda q: self.path(q, u), _ev(self.base, z))
        if u <= 0:
            return _ev(self.fa, z)
        if u >= 1:
            return _ev(self.fb, z)
        with np.errstate(all="ignore"):
            return (1 - u) * _ev(self.fa, z) + u * _ev(self.fb, z)

    # -- sampling, once
    def prepare(self, C: _Curves, F: _Frame, tol: float, depth: int, n0: int, cap: int):
        if self._s is not None:
            return
        if self.path is not None:
            us = (0.0, 0.25, 0.5, 0.75, 1.0)
            maps = [lambda z, u=u: self.map(z, u) for u in us]
        else:
            maps = [lambda z: _ev(self.fa, z), lambda z: _ev(self.fb, z)]
        s = _refine(C, maps, F, tol, depth, n0, cap)
        z = C.z(s)
        cid = np.floor(s / 2).astype(np.int64)
        same = cid[1:] == cid[:-1]
        self._s, self._z, self._cid, self._same = s, z, cid, same
        if self.path is None:
            Wa, Wb = _ev(self.fa, z), _ev(self.fb, z)
            self._Wa, self._Wb = Wa, Wb
            self._brk_a = _breaks(Wa, s, same, lambda q: _ev(self.fa, C.z(q)), F)
            self._brk_b = _breaks(Wb, s, same, lambda q: _ev(self.fb, C.z(q)), F)
        else:
            self._zb = _ev(self.base, z)

    def at(self, u):
        """(image points, broken segments) at u."""
        if self.path is None:
            if u <= 0:
                return self._Wa, self._brk_a
            if u >= 1:
                return self._Wb, self._brk_b
            Wa = np.where(np.isfinite(self._Wa), self._Wa, 0)
            Wb = np.where(np.isfinite(self._Wb), self._Wb, 0)
            return Wa + (Wb - Wa) * u, self._brk_a | self._brk_b
        W = _ev(lambda q: self.path(q, u), self._zb)
        return W, _breaks(W, self._s, self._same, lambda q: self.map(_curves_of(self).z(q), u), self._F)


def _curves_of(m):
    return m._C


def _refine(C: _Curves, maps, F: _Frame, tol, depth, n0, cap):
    """Parameters s of the samples: every curve's knots and n0 even steps, then intervals halved (all at once,
    level by level) while the middle of any map's image strays more than ``tol`` pt from its chord."""
    parts = []
    for c in range(C.n):
        parts.append(np.linspace(2 * c, 2 * c + 1, n0 + 1))
        parts.append(C.knots[c])
    s = np.unique(np.concatenate(parts))
    Z = C.z(s)
    Ws = [m(Z) for m in maps]
    same = np.floor(s[1:] / 2) == np.floor(s[:-1] / 2)
    lo, hi = s[:-1][same], s[1:][same]
    wlo = [W[:-1][same] for W in Ws]
    whi = [W[1:][same] for W in Ws]
    keep = [s]
    total = len(s)
    x0, y0, x1, y1 = F.box
    mg = 0.5 * max(F.P.w, F.P.h)
    for _ in range(depth):
        if not len(lo) or total > cap:
            break
        m = 0.5 * (lo + hi)
        Zm = C.z(m)
        wm = [mp(Zm) for mp in maps]
        keep.append(m)
        total += len(m)
        need = np.zeros(len(m), bool)
        sides = None
        for a, b, c in zip(wlo, whi, wm):
            pa, pb, pc = F.pt(np.where(F.bad(a), 0, a)), F.pt(np.where(F.bad(b), 0, b)), F.pt(np.where(F.bad(c), 0, c))
            ba, bb, bc = F.bad(a), F.bad(b), F.bad(c)
            dev = np.hypot(*(pc - 0.5 * (pa + pb)).T)
            fin = ~(ba | bb | bc)
            need |= (fin & (dev > tol)) | (~fin & ~(ba & bb & bc))
            # all three beyond one side of the window (with a margin): nothing there to see
            pts = np.stack([pa, pb, pc], 1)
            s4 = np.stack([(pts[..., 0] < x0 - mg).all(1), (pts[..., 0] > x1 + mg).all(1),
                           (pts[..., 1] < y0 - mg).all(1), (pts[..., 1] > y1 + mg).all(1)], 1) & fin[:, None]
            sides = s4 if sides is None else sides & s4
        need &= ~sides.any(1)
        need &= (hi - lo) > 1e-9
        lo, hi = np.concatenate([lo[need], m[need]]), np.concatenate([m[need], hi[need]])
        wlo = [np.concatenate([a[need], c[need]]) for a, c in zip(wlo, wm)]
        whi = [np.concatenate([c[need], b[need]]) for b, c in zip(whi, wm)]
    return np.unique(np.concatenate(keep))


def _breaks(W, s, same, fn, F: _Frame, k: int = 8):
    """Segments to leave out: across curves, touching a point off to infinity, or jumping (one sub-step carrying
    nearly all of a long step: a pole passed or a branch cut crossed)."""
    bad = F.bad(W)
    brk = ~same | bad[1:] | bad[:-1]
    P = F.pt(np.where(bad, 0, W))
    gap = np.hypot(*(P[1:] - P[:-1]).T)
    sus = np.flatnonzero(~brk & (gap > F.jump))
    if len(sus):
        t = np.linspace(0, 1, k + 1)
        q = s[sus, None] + (s[sus + 1] - s[sus])[:, None] * t[None, :]
        V = fn(q.ravel()).reshape(q.shape)
        Vb = F.bad(V)
        Q = F.pt(np.where(Vb, 0, V))
        g = np.hypot(*(Q[:, 1:] - Q[:, :-1]).transpose(2, 0, 1))
        tv = g.sum(1)
        single = Vb.any(1) | (g.max(1) >= 0.9 * tv)
        brk[sus[single]] = True
    return brk


def _runs(P, valid, box):
    """The visible runs of a long polyline P (n×2 pt) whose segments ``valid`` may be drawn: [(first segment, run)]."""
    if len(P) < 2:
        return []
    A, B = P[:-1], P[1:]
    keep, t0, t1 = clip_segments(A, B, box)
    keep &= valid
    if not keep.any():
        return []
    d = B - A
    s = A + t0[:, None] * d
    e = A + t1[:, None] * d
    cont = np.zeros(len(A), bool)
    cont[1:] = keep[:-1] & keep[1:] & (t1[:-1] >= 1 - 1e-12) & (t0[1:] <= 1e-12)
    idx = np.flatnonzero(keep)
    nxt = np.zeros(len(A), bool)
    nxt[:-1] = cont[1:]
    starts, ends = idx[~cont[idx]], idx[~nxt[idx]]
    return [(i0, np.vstack([s[i0:i0 + 1], e[i0:j + 1]])) for i0, j in zip(starts.tolist(), ends.tolist())]


# ---------------------------------------------------------------- the grid
class ConformalGrid:
    r"""A grid of a rectangle seen through a complex map, as a drawing function.

    The source rectangle ``domain`` (x0, y0, x1, y1; default ``P``'s window) is drawn through the map on the window
    of ``P`` (a :class:`~splinx.draw.Plot`): lines $x = c$ (sky) and $y = c$ (violet) every ``step`` with ``minor``
    subdivisions (fainter), and the two axes (soft), each class one path.

    It starts at the map ``f`` (default the identity). Moves are played in the order made, and each returns its
    animation: ``G.to(g)`` (a straight-line blend from the map shown to $g$, or along ``path(z, u)``, for example
    :func:`power_path`), ``G.apply(g)`` ($g$ of what is there) and ``G.reset()``.

    ``marks`` are source points where a small right-angle mark follows the map: square while the map is conformal
    there, an arc of the true angle (lilac) where it is not (where $f'(z) = 0$; under $z^2$ the right angle at 0
    opens to $180^\circ$). ``critical=True`` rings the critical points of the map moved to (lilac), fading in over
    the move."""

    def __init__(self, P, f=None, domain=None, step: float = 0.5, minor: int = 2, axes: bool = True, marks=(),
                 critical: bool = True, width: float = 1.0, minor_width: float = 0.55, colors=None,
                 axis_color: str | None = None, opacity: float = 100.0, mark_size: float = 7.0, tol: float = 0.25,
                 n0: int = 48, depth: int = 12, cap: int = 60000):
        self.P, self.F = P, _Frame(P)
        self.domain = tuple(map(float, domain)) if domain is not None else (P.xa, P.ya, P.xb, P.yb)
        self.step, self.minor, self.axes = float(step), max(1, int(minor)), axes
        self.marks = np.atleast_1d(np.asarray(marks, complex))
        self.critical, self.width, self.minor_width = critical, width, minor_width
        self.colors, self.axis_color, self.opacity, self.mark_size = colors, axis_color, opacity, mark_size
        self.tol, self.n0, self.depth, self.cap = tol, n0, depth, cap
        self.stages = [f]
        self.moves: list = []
        self._static: dict = {}
        self._crit: dict = {}
        self.s = Value(0.0)
        self.C = self._curves()
        self.__name__ = "ConformalGrid"

    # -- the source lines
    def _curves(self) -> _Curves:
        x0, y0, x1, y1 = self.domain
        sub = self.step / self.minor
        lines, cls = [], []
        for fam, (a, b, lo, hi) in enumerate(((x0, x1, y0, y1), (y0, y1, x0, x1))):
            ks = np.arange(int(np.ceil(a / sub - 1e-9)), int(np.floor(b / sub + 1e-9)) + 1)
            for k in ks:
                c = k * sub
                if k == 0 and self.axes:
                    kind = 4
                else:
                    kind = 2 * fam + (0 if k % self.minor == 0 else 1)  # 0/2 major, 1/3 minor
                p = np.array([c + 1j * lo, c + 1j * hi]) if fam == 0 else np.array([lo + 1j * c, hi + 1j * c])
                lines.append(p)
                cls.append(kind)
        return _Curves(lines, cls)

    # -- moves
    def _add(self, fb, move, ease):
        self.stages.append(fb)
        self.moves.append(move)
        move._C, move._F = self.C, self.F
        return self.s.to(float(len(self.moves)), ease)

    def to(self, g, path=None, ease=None) -> Animation:
        """Move from the map shown to ``g``, by a straight-line blend or along ``path(z, u)`` ($u$ from 0 to 1, ending
        at $g$)."""
        fa = self.stages[-1]
        return self._add(g, _Move(fa, g, path, None), ease)

    def apply(self, g, path=None, ease=None) -> Animation:
        """Compose: the grid goes to $g$ of what is there (blended straight, or along ``path(w, u)``)."""
        fa = self.stages[-1]

        def comp(z, fa=fa, g=g):
            return _ev(g, _ev(fa, z))
        return self._add(comp, _Move(fa, comp, path, fa if path is not None else None), ease)

    def reset(self, ease=None) -> Animation:
        """Back to the identity (a straight-line blend)."""
        return self.to(None, ease=ease)

    # -- state
    def where(self):
        """(move index or None, u): the move shown now and how far it is (None: a stage at rest)."""
        s = float(self.s())
        n = len(self.moves)
        if n == 0:
            return None, 0
        k = int(np.clip(np.floor(s), 0, n - 1))
        u = min(1.0, max(0.0, s - k))
        if u <= 0 and k == 0:
            return None, 0
        return k, u

    def map_now(self):
        """The map shown now, as a function of source points."""
        k, u = self.where()
        if k is None:
            f = self.stages[0]
            return lambda z: _ev(f, z)
        m = self.moves[k]
        return lambda z: m.map(z, u)

    def _move_now(self):
        k, u = self.where()
        if k is None:
            m = self._static.get(0)
            if m is None:
                m = self._static[0] = _Move(self.stages[0], self.stages[0])
                m._C, m._F = self.C, self.F
            return m, 0.0, None
        return self.moves[k], u, k

    def _at(self):
        """(move, image points, broken segments) now; the last one kept (a frame asks more than once)."""
        m, u, _ = self._move_now()
        m.prepare(self.C, self.F, self.tol, self.depth, self.n0, self.cap)
        key = (id(m), u)
        if getattr(self, "_last", (None,))[0] != key:
            self._last = (key, m, *m.at(u))
        return self._last[1:]

    def runs(self) -> dict:
        """The visible runs (pt) of each class now: {"x", "x_minor", "y", "y_minor", "axes"}."""
        m, W, brk = self._at()
        P = self.F.pt(np.where(self.F.bad(W), 0, W))
        names = ("x", "x_minor", "y", "y_minor", "axes")
        out = {n: [] for n in names}
        for i0, run in _runs(P, ~brk, self.F.box):
            out[names[int(self.C.cls[m._cid[i0]])]].append(run)
        return out

    # -- marks
    def _mark_shapes(self):
        """(squares: list of 3-point polylines, arcs: list of (polyline, centre)) in pt, now."""
        if not len(self.marks):
            return [], []
        f = self.map_now()
        F = self.F
        x0, y0, x1, y1 = self.domain
        eps = 1e-4 * max(x1 - x0, y1 - y0)
        z0 = self.marks
        c, w1, w2 = f(z0), f(z0 + eps), f(z0 + 1j * eps)
        sq, arcs = [], []
        s = self.mark_size
        for k in range(len(z0)):
            if not (np.isfinite(c[k]) and np.isfinite(w1[k]) and np.isfinite(w2[k])):
                continue
            d1, d2 = w1[k] - c[k], w2[k] - c[k]
            if abs(d1) < 1e-300 or abs(d2) < 1e-300:
                continue
            ang = float(np.angle(d2 / d1)) % (2 * np.pi)
            C = F.pt(c[k])
            bx = F.box
            if not (bx[0] - s <= C[0] <= bx[2] + s and bx[1] - s <= C[1] <= bx[3] + s):
                continue
            if abs(ang - np.pi / 2) < np.radians(2.5):
                # conformal here: the mark turns with f′ (1 → f′, i → i f′), square by construction
                D = complex(cderiv(f, z0[k], 1e-6 * max(1.0, x1 - x0)))
                if not np.isfinite(D) or D == 0:
                    D = d1
                u1 = D / abs(D)
                e1 = np.array([u1.real * F.kx, u1.imag * F.ky])
                e2 = np.array([-u1.imag * F.kx, u1.real * F.ky])
                e1, e2 = e1 / np.hypot(*e1), e2 / np.hypot(*e2)
                sq.append(np.array([C + s * e1, C + s * (e1 + e2), C + s * e2]))
            else:
                a0 = float(np.angle(d1))
                th = a0 + np.linspace(0, ang, max(8, int(ang / 0.08)))
                r = 1.25 * s
                # a circle in data (y up) drawn in pt: the plot's scale per axis keeps it round when it is square
                p = np.c_[C[0] + r * np.cos(th), C[1] - r * np.sin(th)]
                arcs.append((p, C))
        return sq, arcs

    def critical_now(self):
        """Critical points of the map being moved to (source points) and their images now, with the fade level."""
        k, u = self.where()
        if not self.critical:
            return np.zeros(0, complex), np.zeros(0, complex), 0.0
        idx = 0 if k is None else k + 1
        cp = self._crit.get(idx)
        if cp is None:
            f = self.stages[idx]
            cp = self._crit[idx] = (critical_points(lambda z: _ev(f, z), self.domain) if f is not None
                                    else np.zeros(0, complex))
        lvl = 1.0 if k is None else u
        return cp, self.map_now()(cp) if len(cp) else cp, lvl

    def lines_data(self, kind: str | None = None) -> list:
        """The lines as they are now in data units, to lift onto a :class:`RiemannSphere`.

        They are complex polylines, cut at poles and branch cuts and not clipped to the window, of one class (``kind``:
        "x", "x_minor", "y", "y_minor", "axes") or all; for example ``R.add_curves(lambda: G.lines_data("x"), …)``."""
        m, W, brk = self._at()
        names = ("x", "x_minor", "y", "y_minor", "axes")
        cls = self.C.cls[m._cid[:-1]]
        ok = ~brk
        if kind is not None:
            ok &= cls == names.index(kind)
        idx = np.flatnonzero(np.diff(np.r_[0, ok.astype(np.int8), 0]))
        return [W[a:b + 1] for a, b in zip(idx[::2], idx[1::2])]

    def style(self) -> dict:
        """{class: (colour, width, opacity 0–100)} as drawn."""
        t = T()
        cx, cy = (self.colors or (t.sky, t.violet))
        op = self.opacity
        return {"x": (cx, self.width, 0.85 * op), "x_minor": (cx, self.minor_width, 0.42 * op),
                "y": (cy, self.width, 0.85 * op), "y_minor": (cy, self.minor_width, 0.42 * op),
                "axes": (self.axis_color or t.soft, self.width * 1.25, 0.95 * op)}

    # -- drawing
    def __call__(self):
        t = T()
        op = self.opacity
        look = self.style()
        R = self.runs()
        for name in ("x_minor", "y_minor", "x", "y", "axes"):
            if R[name]:
                col, w, a = look[name]
                _draw.multi(R[name], stroke=col, width=w, fill=None, opacity=a)
        sq, arcs = self._mark_shapes()
        if sq:
            _draw.multi(sq, stroke=t.ink, width=1.1, fill=None, opacity=op * 0.95)
        if arcs:
            _draw.multi([a for a, _ in arcs], stroke=t.lilac, width=1.4, fill=None, opacity=op)
        cp, img, lvl = self.critical_now()
        if len(cp) and lvl > 0.01:
            pts = self.F.pt(img[np.isfinite(img)])
            bx = self.F.box
            pts = [p for p in pts if bx[0] <= p[0] <= bx[2] and bx[1] <= p[1] <= bx[3]]
            if pts:
                _draw.dots(pts, 5.5, t.lilac, opacity=op * 0.28 * lvl)
                _draw.dots(pts, 2.4, t.lilac, opacity=op * lvl)


# ---------------------------------------------------------------- applying to anything
def _lines_as_cubics(P):
    a, b = P[:-1], P[1:]
    return np.stack([a, a + (b - a) / 3, a + 2 * (b - a) / 3, b], 1)


class ApplyConformal(Warp):
    """Apply a complex map to a conformal grid or to any drawing on a plot, bending it into its image.

    On a :class:`ConformalGrid` it is the grid's next move, $f$ of what is there (as ``G.apply(f, path)``). On any
    drawing ``obj`` on the window of ``P``, its curves are refined once against $f$ (``tol`` pt), open ones cut at
    poles and branch cuts and clipped to the window, and all blended from where they are to their images (or moved
    along ``path(z, u)``). The bent drawing stays."""

    def __new__(cls, obj, f=None, P=None, path=None, ease=None, **kw):
        if isinstance(obj, ConformalGrid):
            return obj.apply(f, path=path, ease=ease)
        return super().__new__(cls)

    def __init__(self, obj, f=None, P=None, path=None, ease=None, tol: float = 0.25, depth: int = 10):
        if P is None:
            raise ValueError("ApplyConformal on a drawing needs P (the plot whose data coordinates it lives in)")
        super().__init__(obj, None, P, 3.0, ease)
        self.f, self.path, self.tol, self.depth = f, path, tol, depth
        self.F = _Frame(P)
        self._prep = None

    def prepare(self, seq=None):
        _Captured.prepare(self, seq)
        if self._prep is not None:
            return
        from ..anim.morphs import _B8
        F = self.F
        polys, owner, closed = [], [], []
        for i, it in enumerate(self._d.items):
            for sg, c in it.subs:
                sg = np.asarray(sg, float)
                if not len(sg):
                    continue
                pts = np.einsum("tk,nkd->ntd", _B8, sg)
                p = np.vstack([pts[0, :1], pts[:, 1:].reshape(-1, 2)])
                polys.append((p[:, 0] - F.ox) / F.kx + 1j * (p[:, 1] - F.oy) / F.ky)
                owner.append(len(closed))
                closed.append((i, bool(c)))
        if not polys:
            self._prep = (None, None, [])
            return
        C = _Curves(polys, owner)
        m = _Move(None, self.f, self.path, None)
        m._C, m._F = C, F
        m.prepare(C, F, self.tol, self.depth, 16, 60000)
        self._prep = (C, m, closed)

    def _items(self, u):
        from ..anim.morphs import Item
        self.prepare()
        C, m, closed = self._prep
        if C is None:
            return []
        W, brk = m.at(u)
        bad = self.F.bad(W)
        P = self.F.pt(np.where(bad, 0, W))
        subs: dict = {}
        cid = m._cid
        # closed subpaths (fills) stay whole: their finite points, unclipped
        for k, (i, c) in enumerate(closed):
            if c:
                sel = (cid == k) & ~bad
                if sel.sum() >= 3:
                    subs.setdefault(i, []).append((_lines_as_cubics(np.vstack([P[sel], P[sel][:1]])), True))
        is_closed = np.array([c for _, c in closed], bool)
        valid = ~brk & ~is_closed[C.cls[cid[:-1]]]
        for i0, run in _runs(P, valid, self.F.box):
            i = closed[int(C.cls[cid[i0]])][0]
            subs.setdefault(i, []).append((_lines_as_cubics(run), False))
        out = []
        for i, it in enumerate(self._d.items):
            if i in subs:
                out.append(Item(subs[i], it.look, it.key, it.meta, it.src))
        return out
