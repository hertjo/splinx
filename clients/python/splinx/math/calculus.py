"""Calculus: function plots with clean cuts at poles and jumps, derivatives, secants turning into tangents, and
limits told with ε and δ.

    P = sx.Plot(40, 20, 400, 240, (-6, 6), (-4, 4))
    sm.fplot(P, np.tan)                         # adaptive, cut at every pole, clipped to the window
    sm.fplot(P, lambda x: np.sin(1 / x), color=sm.math_theme().violet)
    sm.derivative(np.sin, 1.0)                  # cos 1 to the last digit (complex step)
    tg = sm.Tangent(P, f, x=1.0, h=2.0)         # the secant through x and x + h, with its slope
    sx.add(tg); sx.play(tg.approach(0))         # h → 0: the secant turns into the tangent
    ed = sm.EpsilonDelta(P, f, a=1.0, eps=0.8)  # ε band (sky), the δ it allows (violet), δ(ε) computed
    sx.add(ed, ed.lens((300, 20, 160, 110)))    # a zoomed view that follows the bands in
    sx.play(ed.shrink(0.05))

Derivatives use the complex step f′(x) = Im f(x + ih) / h (h = 1e-20: no cancellation, exact to rounding) when f
accepts complex numbers and is analytic there; otherwise (abs, floor, np.maximum, …) a 5-point stencil with one
Richardson step (error O(h⁶)).
"""
from __future__ import annotations

import numpy as np

from .. import draw as _draw
from ..anim.insets import Inset
from ..anim.timeline import Animation, Value
from ._glyphs import label as _label
from .sampling import clip_polyline, sample_function
from .theme import T

__all__ = ["fplot", "derivative", "Tangent", "EpsilonDelta", "epsilon_delta"]


def fplot(P, f, a: float | None = None, b: float | None = None, color: str | None = None, width: float = 1.4,
          tol: float = 0.25, dash=None, opacity=None, clip: bool = True) -> list:
    """y = f(x) on ``P`` (a :class:`~splinx.draw.Plot`) from ``a`` to ``b`` (default: the window), sampled
    adaptively (``tol`` pt off the true curve at most), cut at poles and jumps, clipped to the window; one path.
    ``f`` takes numpy arrays. Returns the drawn runs in pt."""
    runs = _runs(P, f, a, b, tol, clip)
    _stroke(runs, color or T().sky, width, dash, opacity)
    return runs


def _runs(P, f, a=None, b=None, tol=0.25, clip=True) -> list:
    a = P.xa if a is None else a
    b = P.xb if b is None else b
    if not b > a:
        return []
    pieces = sample_function(f, a, b, P, tol=tol)
    box = _box(P)
    runs = []
    for xs, ys in pieces:
        pts = np.c_[P.X(xs), P.Y(np.clip(ys, P.ya - 1e3 * (P.yb - P.ya), P.yb + 1e3 * (P.yb - P.ya)))]
        runs += clip_polyline(pts, box) if clip else [pts]
    return runs


def _stroke(runs, color, width, dash=None, opacity=None):
    if runs:
        look = {"stroke": color, "width": width, "fill": None}
        if dash is not None:
            look["dash"] = dash
        if opacity is not None:
            look["opacity"] = opacity
        _draw.multi(runs, **look)


def _box(P) -> tuple:
    return (P.x0, P.y0, P.x0 + P.w, P.y0 + P.h)


def _f(f, x):
    with np.errstate(all="ignore"):
        return np.asarray(f(np.asarray(x, float)), float)


# ---------------------------------------------------------------- derivatives
def _complex_step(f, x):
    """Im f(x + ih)/h with h = 1e-20, or None when f doesn't take complex numbers or drops the imaginary part."""
    h = 1e-20
    try:
        with np.errstate(all="ignore"):
            y = np.asarray(f(np.asarray(x, float) + 1j * h))
    except (TypeError, ValueError, AttributeError):
        return None
    if not np.iscomplexobj(y):
        return None
    return y.imag / h


def _richardson(f, x, h=None):
    """5-point stencil, then one Richardson step (h and h/2): O(h⁶)."""
    x = np.asarray(x, float)
    h = (2e-3 * np.maximum(1.0, np.abs(x))) if h is None else np.asarray(h, float)

    def d(s):
        return (_f(f, x - 2 * s) - 8 * _f(f, x - s) + 8 * _f(f, x + s) - _f(f, x + 2 * s)) / (12 * s)
    return (64 * d(h / 2) - d(h)) / 63


def _richardson2(f, x, h=None):
    x = np.asarray(x, float)
    h = (5e-3 * np.maximum(1.0, np.abs(x))) if h is None else np.asarray(h, float)

    def d(s):
        return (-_f(f, x - 2 * s) + 16 * _f(f, x - s) - 30 * _f(f, x) + 16 * _f(f, x + s) - _f(f, x + 2 * s)) \
            / (12 * s * s)
    return (64 * d(h / 2) - d(h)) / 63


def derivative(f, x, n: int = 1, method: str = "auto", h: float | None = None):
    """f′(x) (``n=2``: f″(x)) for numbers or arrays ``x``; ``f`` takes numpy arrays.

    ``method``: "complex" (Im f(x + ih)/h, exact to rounding for analytic f taking complex numbers), "richardson"
    (5-point stencil + one Richardson step, any smooth f) or "auto": the complex step when f takes complex numbers
    and agrees with a quick difference, else Richardson. ``h``: the step for Richardson (default 2e-3·max(1, |x|))."""
    if n not in (1, 2):
        raise ValueError("derivative: n is 1 or 2")
    scalar = np.ndim(x) == 0
    x = np.asarray(x, float)
    if n == 2:
        out = _richardson2(f, x, h)
    elif method == "richardson":
        out = _richardson(f, x, h)
    else:
        cs = _complex_step(f, x)
        if method == "complex":
            if cs is None:
                raise TypeError("derivative: f does not take complex numbers (use method='richardson')")
            out = cs
        elif cs is None:
            out = _richardson(f, x, h)
        else:
            # trust the complex step only where it agrees with a cheap central difference (abs, max … drop it)
            s = 1e-5 * np.maximum(1.0, np.abs(x))
            cd = (_f(f, x + s) - _f(f, x - s)) / (2 * s)
            ok = np.abs(cs - cd) <= 1e-4 * (1 + np.abs(cd))
            out = cs if np.all(ok) else np.where(ok, cs, _richardson(f, x, h))
    out = np.asarray(out, float)
    return float(out) if scalar else out


# ---------------------------------------------------------------- secant → tangent
class Tangent:
    """The secant of y = f(x) through x and x + h on the plot ``P``, as a drawing function: the line across the
    window (violet while it is a secant, turning sky as h → 0), the run Δx and rise Δy (dashed), the two points,
    and a slope readout (``readout``: True for the top left of the window, (x, y) or False). At h = 0 it is the
    tangent, its slope :func:`derivative`. ``curve``: also draw y = f(x) (True: ink; a colour; False: not).

    ``tg.x`` and ``tg.h`` are Values: ``tg.approach(0)`` shrinks h, ``tg.move(x)`` slides the point; both are
    animations. ``tg.slope()`` is the slope now."""

    def __init__(self, P, f, x: float = 0.0, h: float = 1.0, curve=True, readout=True, size: float = 10.0,
                 legs: bool = True, width: float = 1.6):
        self.P, self.f = P, f
        self.x, self.h = Value(float(x)), Value(float(h))
        self.h0 = max(abs(float(h)), 1e-9)
        self.curve, self.readout, self.size, self.legs, self.width = curve, readout, size, legs, width
        self._curve_runs = None
        self._dcache: dict = {}
        self.__name__ = "Tangent"

    def approach(self, h: float = 0.0, ease=None) -> Animation:
        """h glides to ``h`` (0: the tangent)."""
        return self.h.to(float(h), ease)

    def move(self, x: float, ease=None) -> Animation:
        """The point glides to ``x`` (the second point keeps its distance h)."""
        return self.x.to(float(x), ease)

    def deriv(self, x: float) -> float:
        k = round(float(x), 12)
        d = self._dcache.get(k)
        if d is None:
            if len(self._dcache) > 4096:
                self._dcache.clear()
            d = self._dcache[k] = derivative(self.f, k)
        return d

    def slope(self, x: float | None = None, h: float | None = None) -> float:
        """(f(x + h) − f(x)) / h, or f′(x) when h is (nearly) 0."""
        x = float(self.x()) if x is None else x
        h = float(self.h()) if h is None else h
        if abs(h) < 1e-7 * max(1.0, abs(x)):
            return self.deriv(x)
        return float((_f(self.f, x + h) - _f(self.f, x)) / h)

    def __call__(self):
        t = T()
        P = self.P
        x, h = float(self.x()), float(self.h())
        y = float(_f(self.f, x))
        m = self.slope(x, h)
        u = min(1.0, abs(h) / self.h0)  # 1: a full secant, 0: the tangent
        from ..anim.morphs import lerp_color
        col = lerp_color(t.sky, t.violet, u ** 0.5)
        if self.curve is not False:
            if self._curve_runs is None:
                self._curve_runs = _runs(P, self.f)
            _stroke(self._curve_runs, t.ink if self.curve is True else self.curve, 1.5)
        box = _box(P)
        if np.isfinite(y) and np.isfinite(m):
            xs = np.array([P.xa, P.xb])
            line = np.c_[P.X(xs), P.Y(y + m * (xs - x))]
            runs = clip_polyline(line, box)
            _stroke(runs, col, self.width)
        x1, y1 = x + h, float(_f(self.f, x + h))
        p0 = (float(P.X(x)), float(P.Y(y)))
        p1 = (float(P.X(x1)), float(P.Y(y1)))
        if self.legs and u > 0.02 and np.isfinite(y1):
            corner = (p1[0], p0[1])
            legs = clip_polyline(np.array([p0, corner, p1]), box)
            _stroke(legs, t.soft, 0.9, dash=[3, 2.5], opacity=90 * min(1.0, 3 * u))
            s = self.size * 0.85
            if abs(p1[0] - p0[0]) > 2.2 * s:
                below = p1[1] < p0[1]
                _label(r"$\Delta x$", (p0[0] + p1[0]) / 2, p0[1] + (s * 1.15 if below else -s * 0.45), s, t.soft,
                       "center", opacity=90 * min(1.0, 3 * u))
            if abs(p1[1] - p0[1]) > 1.6 * s:
                right = p1[0] >= p0[0]
                _label(r"$\Delta y$", p1[0] + (4 if right else -4), (p0[1] + p1[1]) / 2 + s * 0.35, s, t.soft,
                       "left" if right else "right", opacity=90 * min(1.0, 3 * u))
        pts = [p for p in (p0,) if box[0] <= p[0] <= box[2] and box[1] <= p[1] <= box[3]]
        if u > 0.02 and box[0] <= p1[0] <= box[2] and box[1] <= p1[1] <= box[3]:
            _draw.dots([p1], 3.0, t.violet, opacity=100 * min(1.0, 3 * u))
        if pts:
            _draw.dots(pts, 3.2, t.ink)
        if self.readout:
            from ..anim.timeline import decimal
            rx, ry = (P.x0 + 6, P.y0 + self.size * 1.5) if self.readout is True else self.readout
            pre = r"$\Delta y / \Delta x = $" if u > 0.02 else r"$f'(x) = $"
            decimal(m if np.isfinite(m) else 0.0, rx, ry, self.size, 2, col, prefix=pre)


# ---------------------------------------------------------------- ε and δ
def epsilon_delta(f, a: float, eps: float, L: float | None = None, delta_max: float = 1.0, levels: int = 14,
                  n: int = 256) -> float:
    """The largest δ ≤ ``delta_max`` with |f(x) − L| < ε for every 0 < |x − a| < δ (``L`` default: the limit of f
    at a, see :meth:`EpsilonDelta.limit_of`). Found by scanning outward from a on both sides and zooming into the
    first violation (``n`` samples, ``levels`` zooms); 0.0 when there is none (a jump wider than 2ε, or L not the
    limit): "no δ"."""
    if L is None:
        L = EpsilonDelta.limit_of(f, a)
    eps = float(eps)
    if not eps > 0:
        return 0.0
    best = float(delta_max)
    for side in (1.0, -1.0):
        lo, hi = 0.0, float(delta_max)
        found = False
        for _ in range(levels):
            d = np.linspace(lo, hi, n + 1)[1:]
            with np.errstate(all="ignore"):
                y = _f(f, a + side * d)
            bad = ~(np.abs(y - L) < eps)
            if not bad.any():
                break
            k = int(np.argmax(bad))
            found = True
            lo, hi = (lo if k == 0 else float(d[k - 1])), float(d[k])
            if hi - lo <= 1e-15 * max(1.0, abs(a)) + 1e-15 * delta_max:
                break
        best = min(best, lo if found else delta_max)
    return max(0.0, best)


class EpsilonDelta:
    """lim_{x→a} f(x) = L told with bands, as a drawing function on the plot ``P``: the ε band L ± ε (sky, across
    the window), the δ band a ± δ (violet, full height) with δ = δ(ε) the largest that keeps the graph over the
    punctured δ band inside the ε band (:func:`epsilon_delta`), that piece of the graph lit (sky), the point (a, L)
    (a ring when f(a) ≠ L or is undefined), labels and a readout of ε and δ (``readout``: True for the top left,
    (x, y) or False). When no δ works (a jump, or L not the limit) the δ band collapses and the readout says "no δ".

    ``ed.eps`` is a Value: ``ed.shrink(eps)`` animates it. ``ed.lens(window)``: a zoomed view (an inset) that
    follows the bands in as ε shrinks, the graph redrawn crisply at its scale. ``L``: default the limit of f at a
    (the two one-sided values when they agree)."""

    def __init__(self, P, f, a: float, L: float | None = None, eps: float = 0.5, delta_max: float | None = None,
                 curve=True, readout=True, size: float = 10.0, labels: bool = True):
        self.P, self.f, self.a = P, f, float(a)
        self.L = self.limit_of(f, self.a) if L is None else float(L)
        self.eps = Value(float(eps))
        self.delta_max = (0.5 * min(self.a - P.xa, P.xb - self.a) if delta_max is None else float(delta_max))
        self.curve, self.readout, self.size, self.labels = curve, readout, size, labels
        self._runs = None
        self._cache: dict = {}
        self.__name__ = "EpsilonDelta"

    @staticmethod
    def limit_of(f, a: float) -> float:
        """The two-sided limit of f at a when the one-sided values (just left and right of a) agree, else f(a) if
        it is defined, else the right-hand value."""
        s = 1e-9 * max(1.0, abs(a))
        left, right = float(_f(f, a - s)), float(_f(f, a + s))
        if np.isfinite(left) and np.isfinite(right) and abs(left - right) <= 1e-6 * (1 + abs(left)):
            return 0.5 * (left + right)
        fa = float(_f(f, a))
        return fa if np.isfinite(fa) else right

    def shrink(self, eps: float, ease=None) -> Animation:
        """ε glides to ``eps``; δ follows."""
        return self.eps.to(float(eps), ease)

    def delta(self, eps: float | None = None) -> float:
        """δ(ε) (0.0: no δ)."""
        e = float(self.eps()) if eps is None else float(eps)
        k = round(e, 12)
        d = self._cache.get(k)
        if d is None:
            if len(self._cache) > 4096:
                self._cache.clear()
            d = self._cache[k] = epsilon_delta(self.f, self.a, e, self.L, self.delta_max)
        return d

    def no_delta(self, eps: float | None = None) -> bool:
        return self.delta(eps) <= 1e-12 * max(1.0, self.delta_max)

    def lens(self, window, pad: float = 2.6, shown: bool = True, color: str | None = None, **kw) -> "EpsilonDeltaLens":
        """A zoomed view of the bands in ``window`` (x, y, w, h): an :class:`~splinx.anim.insets.Inset` whose
        region follows (a, L), ``pad`` × δ wide and ``pad`` × ε high, so the bands keep their size there while
        the main plot's shrink; the graph is resampled at the lens's scale. ``sx.add`` it; ``lens.show()``."""
        return EpsilonDeltaLens(self, window, pad=pad, shown=shown, color=color or T().lilac, **kw)

    # ---------------------------------------------------------------- drawing
    def __call__(self):
        self.draw(self.P)

    def draw(self, P, lens: bool = False):
        """The picture on ``P`` (the lens draws it again on its own window)."""
        t = T()
        e = float(self.eps())
        d = self.delta(e)
        nod = self.no_delta(e)
        a, L = self.a, self.L
        box = _box(P)
        x0, y0, x1, y1 = box

        def band_y(lo, hi):
            top, bot = max(y0, float(P.Y(hi))), min(y1, float(P.Y(lo)))
            return top, bot

        # ε band
        top, bot = band_y(L - e, L + e)
        if bot > top:
            _draw.rect(x0, top, x1 - x0, bot - top, fill=t.sky, stroke=None, opacity=14)
            edges = [[(x0, yy), (x1, yy)] for yy in (float(P.Y(L + e)), float(P.Y(L - e))) if y0 <= yy <= y1]
            _stroke(edges, t.sky, 0.9, dash=[4, 3])
        # δ band
        if not nod:
            left, right = max(x0, float(P.X(a - d))), min(x1, float(P.X(a + d)))
            if right > left:
                _draw.rect(left, y0, right - left, y1 - y0, fill=t.violet, stroke=None, opacity=20)
                edges = [[(xx, y0), (xx, y1)] for xx in (float(P.X(a - d)), float(P.X(a + d))) if x0 <= xx <= x1]
                _stroke(edges, t.violet, 0.9, dash=[4, 3])
        # the graph, and its piece over the δ band
        if self.curve is not False:
            if lens:
                runs = _runs(P, self.f)
            else:
                if self._runs is None:
                    self._runs = _runs(P, self.f)
                runs = self._runs
            _stroke(runs, t.ink if self.curve is True else self.curve, 1.5)
            if not nod and d > 0:
                lit = _runs(P, self.f, max(P.xa, a - d), min(P.xb, a + d))
                _stroke(lit, t.sky, 2.6)
        # the point (a, L)
        px, py = float(P.X(a)), float(P.Y(L))
        if x0 <= px <= x1 and y0 <= py <= y1:
            fa = float(_f(self.f, a))
            if np.isfinite(fa) and abs(fa - L) <= 1e-9 * (1 + abs(L)):
                _draw.dots([(px, py)], 3.0, t.ink)
            else:
                _draw.circle(px, py, 3.2, fill=t.bg, stroke=t.ink, width=1.2)
                fy = float(P.Y(fa)) if np.isfinite(fa) else None
                if fy is not None and y0 <= fy <= y1:
                    _draw.dots([(px, fy)], 3.0, t.ink)
        s = self.size * 0.9
        if self.labels and not lens:
            ly = float(P.Y(L + e))
            if y0 + s <= ly <= y1:
                _label(r"$L + \varepsilon$", x1 - 4, ly - 3, s, t.sky, "right")
            if not nod:
                rx = float(P.X(a + d))
                if x0 <= rx <= x1 - 2:
                    _label(r"$a + \delta$", rx + 3, y1 - 5, s, t.violet, "left")
        if self.readout and not lens:
            from ..anim.timeline import decimal
            rx, ry = (P.x0 + 6, P.y0 + self.size * 1.5) if self.readout is True else self.readout
            w = decimal(e, rx, ry, self.size, 3 if e < 0.095 else 2, t.sky, prefix=r"$\varepsilon = $")
            if nod:
                _label(r"no $\delta$", rx + w + self.size, ry, self.size, t.lilac)
            else:
                decimal(d, rx + w + self.size, ry, self.size, 3 if d < 0.095 else 2, t.violet, prefix=r"$\delta = $")


class EpsilonDeltaLens(Inset):
    """The zoomed view of an :class:`EpsilonDelta` (see :meth:`EpsilonDelta.lens`): an inset whose region follows
    the bands, with the picture redrawn at the window's scale (thin lines, a resampled graph) instead of
    enlarged."""

    def __init__(self, ed: EpsilonDelta, window, pad: float = 2.6, min_size: float = 1.5, **kw):
        self.ed, self.pad, self.min_size = ed, float(pad), float(min_size)
        super().__init__(self._region, window, **kw)
        self.__name__ = "EpsilonDeltaLens"

    def _region(self):
        ed, P = self.ed, self.ed.P
        e = float(ed.eps())
        d = ed.delta(e)
        sxp, syp = P.w / (P.xb - P.xa), P.h / (P.yb - P.ya)
        wx, wy, ww, wh = self.frame()
        aspect = ww / max(wh, 1e-9)
        hy = max(self.min_size, self.pad * e * syp)
        hx = self.pad * d * sxp if not ed.no_delta(e) else 0.0
        if hx / hy < aspect:
            hx = hy * aspect
        else:
            hy = hx / aspect
        cx, cy = float(P.X(ed.a)), float(P.Y(ed.L))
        return (cx - hx, cy - hy, cx + hx, cy + hy)

    def draw(self, items, bg=None):
        from ..anim.insets import _connectors
        s = float(np.clip(self.shown(), 0.0, 1.0))
        if s <= 0:
            return
        t = T()
        x0, y0, x1, y1 = self.region
        wx, wy, ww, wh = self.window
        op = 100 * min(1.0, s / 0.35)
        if self.lines:
            segs = _connectors((x0, y0, x1, y1), (wx, wy, wx + ww, wy + wh))
            if segs:
                _draw.multi(segs, stroke=self.color, width=self.width * 0.6, opacity=55 * op / 100)
        _draw.rect(x0, y0, x1 - x0, y1 - y0, fill=None, stroke=self.color, width=self.width, opacity=op)
        _draw.rect(wx, wy, ww, wh, fill=self.fill or bg or t.bg, stroke=None, opacity=op)
        P = self.ed.P
        sxp, syp = P.w / (P.xb - P.xa), P.h / (P.yb - P.ya)
        xa, xb = P.xa + (x0 - P.x0) / sxp, P.xa + (x1 - P.x0) / sxp
        yb, ya = P.ya + (P.y0 + P.h - y0) / syp, P.ya + (P.y0 + P.h - y1) / syp
        if s > 0.6 and xb > xa and yb > ya:
            from ..draw import Plot
            self.ed.draw(Plot(wx, wy, ww, wh, (xa, xb), (ya, yb)), lens=True)
        _draw.rect(wx, wy, ww, wh, fill=None, stroke=self.color, width=self.width * 1.5, opacity=op)
