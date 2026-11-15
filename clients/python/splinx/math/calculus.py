r"""Plots of functions of one variable with clean cuts at poles and jumps, and their derivatives, limits, Taylor
series and integrals.

This module draws the first-year calculus picture book on a :class:`~splinx.draw.Plot`. It plots functions
adaptively and cuts them cleanly at poles and jumps, computes derivatives, Taylor coefficients and integrals to
rounding accuracy, and animates the classic arguments: secants turning into tangents, limits told with
$\varepsilon$ and $\delta$, Taylor polynomials gaining terms, the fundamental theorem of calculus and Darboux
sums closing in. Functions of several variables are in :mod:`~splinx.math.multivar`, series in
:mod:`~splinx.math.series`.

    P = sx.Plot(40, 20, 400, 240, (-6, 6), (-4, 4))
    sm.fplot(P, np.tan)                         # adaptive, cut at every pole, clipped to the window
    sm.fplot(P, lambda x: np.sin(1 / x), color=sm.math_theme().violet)
    sm.derivative(np.sin, 1.0)                  # cos(1) to the last digit (complex step)
    tg = sm.Tangent(P, f, x=1.0, h=2.0)         # the secant through x and x + h, with its slope
    sx.add(tg); sx.play(tg.approach(0))         # h shrinks to 0: the secant turns into the tangent
    ed = sm.EpsilonDelta(P, f, a=1.0, eps=0.8)  # epsilon band (sky), the delta it allows (violet), computed
    sx.add(ed, ed.lens((300, 20, 160, 110)))    # a zoomed view that follows the bands in
    sx.play(ed.shrink(0.05))
    sm.taylor_coeffs(np.exp, 0, 8)              # one over k factorial (Cauchy integral by FFT)
    sm.convergence_radius(lambda z: 1 / (1 + z**2))   # 1.0: the poles at plus and minus i
    ts = sm.TaylorSeries(P, f, a=0, order=1)    # Taylor polynomial against f, interval of convergence shaded
    sx.add(ts); sx.play(ts.to(12))              # terms join one by one (coefficients lerp in)
    sm.integrate(np.sin, 0, np.pi)              # 2.0 (adaptive Gauss–Legendre)
    acc = sm.Accumulation(P, f, a=0, panel=Q)   # signed area (sky above, violet below), F traced in Q
    sx.add(acc); sx.play(acc.sweep(3))          # with the tangent of slope f(x) on F
    sm.darboux(f, 0, 2, 16)                     # (lower, upper) sums
    D = sm.Darboux(P, f, 0, 2, n=2)             # lower (sky) and upper (violet) rectangles
    sx.add(D); sx.play(D.refine(3))             # each cell splits in two, three times; L and U close in

Derivatives use the complex step

$$f'(x) = \frac{\operatorname{Im} f(x + ih)}{h}, \qquad h = 10^{-20},$$

which has no cancellation and is exact to rounding, when $f$ accepts complex numbers and is analytic there.
Otherwise (``abs``, ``floor``, ``np.maximum``, …) they use a 5-point stencil with one Richardson step, with error
$O(h^6)$.
"""
from __future__ import annotations

import numpy as np

from .. import draw as _draw
from ..anim.insets import Inset
from ..anim.timeline import Animation, Value
from ._glyphs import label as _label
from .sampling import clip_polyline, sample_function
from .theme import T

__all__ = ["fplot", "derivative", "Tangent", "EpsilonDelta", "epsilon_delta", "taylor_coeffs", "convergence_radius",
           "TaylorSeries", "integrate", "Accumulation", "darboux", "Darboux"]


def fplot(P, f, a: float | None = None, b: float | None = None, color: str | None = None, width: float = 1.4,
          tol: float = 0.25, dash=None, opacity=None, clip: bool = True) -> list:
    """Draw the graph of a function on a plot, sampled adaptively and cut cleanly at poles and jumps.

    The graph $y = f(x)$ is drawn on ``P`` (a :class:`~splinx.draw.Plot`) from ``a`` to ``b`` (default: the
    window), sampled adaptively (at most ``tol`` pt off the true curve), cut at poles and jumps and clipped to the
    window, as one path. ``f`` takes numpy arrays. Returns the drawn runs in pt."""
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
    r"""$\operatorname{Im} f(x + ih)/h$ with $h = 10^{-20}$, or None when f doesn't take complex numbers or drops the
    imaginary part."""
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
    """5-point stencil, then one Richardson step ($h$ and $h/2$): $O(h^6)$."""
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
    r"""Compute the first or second derivative of a function at a number or an array of points.

    Returns $f'(x)$ (with ``n=2``: $f''(x)$); ``f`` takes numpy arrays.

    ``method``: ``"complex"`` uses the complex step $\operatorname{Im} f(x + ih)/h$, exact to rounding for analytic
    $f$ taking complex numbers; ``"richardson"`` uses a 5-point stencil and one Richardson step, for any smooth $f$;
    ``"auto"`` takes the complex step when $f$ takes complex numbers and agrees with a quick difference, else
    Richardson. ``h`` is the step for Richardson (default $2 \cdot 10^{-3} \max(1, \lvert x\rvert)$)."""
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
    r"""A secant of a graph that turns into the tangent as its second point slides in, as a drawing function.

    The secant of $y = f(x)$ through $x$ and $x + h$ on the plot ``P`` is drawn as the line across the window
    (violet while it is a secant, turning sky as $h \to 0$), the run $\Delta x$ and rise $\Delta y$ (dashed), the two
    points, and a slope readout (``readout``: True for the top left of the window, (x, y) or False). At $h = 0$ it is
    the tangent, its slope :func:`derivative`. ``curve`` also draws $y = f(x)$ (True: ink; a colour; False: not).

    ``tg.x`` and ``tg.h`` are Values: ``tg.approach(0)`` shrinks $h$ and ``tg.move(x)`` slides the point; both are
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
        """Animate $h$ gliding to ``h`` (0: the tangent)."""
        return self.h.to(float(h), ease)

    def move(self, x: float, ease=None) -> Animation:
        """Animate the point gliding to ``x`` (the second point keeps its distance $h$)."""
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
        """The slope now: $(f(x + h) - f(x))/h$, or $f'(x)$ when $h$ is (nearly) 0."""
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
    r"""Find the largest delta that the epsilon–delta definition of a limit allows for a given epsilon.

    Returns the largest $\delta \le$ ``delta_max`` with $\lvert f(x) - L\rvert < \varepsilon$ for every
    $0 < \lvert x - a\rvert < \delta$ (``L`` default: the limit of $f$ at $a$, see :meth:`EpsilonDelta.limit_of`).
    It is found by scanning outward from $a$ on both sides and zooming into the first violation (``n`` samples,
    ``levels`` zooms). The result is 0.0 when there is none ("no $\delta$"): a jump wider than $2\varepsilon$, or
    $L$ not the limit."""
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
    r"""A limit told with epsilon and delta bands on a plot, as a drawing function.

    It shows $\lim_{x \to a} f(x) = L$ on the plot ``P``: the $\varepsilon$ band $L \pm \varepsilon$ (sky, across the
    window); the $\delta$ band $a \pm \delta$ (violet, full height), with $\delta = \delta(\varepsilon)$ the largest
    that keeps the graph over the punctured $\delta$ band inside the $\varepsilon$ band (:func:`epsilon_delta`); that
    piece of the graph lit (sky); the point $(a, L)$ (a ring when $f(a) \ne L$ or is undefined); and labels and a
    readout of $\varepsilon$ and $\delta$ (``readout``: True for the top left, (x, y) or False). When no $\delta$
    works (a jump, or $L$ not the limit) the $\delta$ band collapses and the readout says "no $\delta$".

    ``ed.eps`` is a Value: ``ed.shrink(eps)`` animates it. ``ed.lens(window)`` is a zoomed view (an inset) that
    follows the bands in as $\varepsilon$ shrinks, the graph redrawn crisply at its scale. ``L`` defaults to the
    limit of $f$ at $a$ (the two one-sided values when they agree)."""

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
        """The two-sided limit of $f$ at $a$ when the one-sided values (just left and right of $a$) agree, else $f(a)$
        if it is defined, else the right-hand value."""
        s = 1e-9 * max(1.0, abs(a))
        left, right = float(_f(f, a - s)), float(_f(f, a + s))
        if np.isfinite(left) and np.isfinite(right) and abs(left - right) <= 1e-6 * (1 + abs(left)):
            return 0.5 * (left + right)
        fa = float(_f(f, a))
        return fa if np.isfinite(fa) else right

    def shrink(self, eps: float, ease=None) -> Animation:
        r"""Animate $\varepsilon$ gliding to ``eps``; $\delta$ follows."""
        return self.eps.to(float(eps), ease)

    def delta(self, eps: float | None = None) -> float:
        r"""The current $\delta(\varepsilon)$ (0.0: no $\delta$)."""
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
        r"""A zoomed view of the bands in ``window`` (x, y, w, h) that follows them in.

        It is an :class:`~splinx.anim.insets.Inset` whose region follows $(a, L)$, ``pad`` times $\delta$ wide and
        ``pad`` times $\varepsilon$ high, so the bands keep their size there while the main plot's shrink; the graph is
        resampled at the lens's scale. ``sx.add`` it; ``lens.show()``."""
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
    """The zoomed view of an :class:`EpsilonDelta`, redrawn at its own scale rather than enlarged.

    See :meth:`EpsilonDelta.lens`: an inset whose region follows the bands, with the picture redrawn at the window's
    scale (thin lines, a resampled graph) instead of enlarged."""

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


# ---------------------------------------------------------------- Taylor series
_RADII = 2.0 ** (np.arange(-20, 9) / 2)


def _cauchy(f, a, r, N):
    r"""($a_k$ for $k < N/2$, $\max \lvert f\rvert$ on the circle) from the Cauchy integral on $\lvert z - a\rvert = r$
    by FFT, or None when the circle is not inside the disc where f is analytic (negative powers show, f not finite, or
    not complex)."""
    z = a + r * np.exp(2j * np.pi * np.arange(N) / N)
    try:
        with np.errstate(all="ignore"):
            y = np.asarray(f(z))
    except (TypeError, ValueError, AttributeError):
        return None
    if y.shape != z.shape or not np.iscomplexobj(y) or not np.isfinite(y).all():
        return None
    M = float(np.abs(y).max()) or 1.0
    c = np.fft.fft(y) / N
    neg = np.abs(c[N // 2 + 1:]).max()
    if neg > 1e-9 * M:
        return None
    with np.errstate(all="ignore"):
        return c[:N // 2] / r ** np.arange(N // 2), M


def taylor_coeffs(f, a: float = 0.0, n: int = 10, N: int = 256, real: bool = True) -> np.ndarray:
    r"""Compute the Taylor coefficients of a function at a point, exact to rounding for analytic functions.

    Returns $a_0, \dots, a_n$ with $f(x) = \sum_k a_k (x - a)^k$. For functions analytic near $a$ that take complex
    numbers they are exact to rounding, from the Cauchy integral

    $$a_k = \frac{1}{2\pi i} \oint \frac{f(z)}{(z - a)^{k+1}}\, dz$$

    on circles of several radii by FFT (circles reaching a singularity are rejected, since negative powers show),
    each $a_k$ taken from the circle with the smallest rounding error. Otherwise a Chebyshev interpolant on
    $[a - \tfrac12, a + \tfrac12]$ is turned into powers. ``real``: real coefficients (the imaginary parts dropped)
    when $f$ is real on the real line."""
    n = int(n)
    scale = max(1.0, abs(a))
    fits = []
    for r in _RADII * scale:
        got = _cauchy(f, a, r, N)
        if got is None:
            continue
        c, M = got
        f0 = complex(np.asarray(_feval(f, a)))
        if not abs(c[0] - f0) <= 1e-8 * M:  # the mean over the circle must be f(a) (catches abs, real parts …)
            continue
        fits.append((r, c, M))
    if fits and n < N // 2:
        k = np.arange(n + 1)
        with np.errstate(all="ignore"):
            err = np.array([M / r ** k for r, _, M in fits])  # rounding error ∝ M / r^k
        best = np.argmin(err, axis=0)
        out = np.array([fits[b][1][j] for j, b in enumerate(best)])
    else:
        out = _cheb_taylor(f, a, n)
    if real:
        out = out.real.astype(float)
    return out


def _feval(f, x):
    with np.errstate(all="ignore"):
        return f(np.asarray([x]))[0]


def _cheb_taylor(f, a, n, rho=0.5, deg=48):
    r"""Taylor coefficients from a Chebyshev interpolant of f on $[a - \rho, a + \rho]$ (any smooth f)."""
    from numpy.polynomial import chebyshev as ch
    m = max(deg, n + 8)
    u = np.cos(np.pi * (np.arange(m + 1) + 0.5) / (m + 1))
    c = ch.chebfit(u, _f(f, a + rho * u), m)
    p = ch.cheb2poly(c)[: n + 1]
    p = np.r_[p, np.zeros(n + 1 - len(p))]
    return p / rho ** np.arange(n + 1)


def convergence_radius(f=None, a: float = 0.0, coeffs=None, poles=None, n: int = 60) -> float:
    r"""Estimate the radius of convergence of the Taylor series of a function at a point.

    With ``poles`` given (complex numbers) it is the distance to the nearest. Otherwise it comes from the
    coefficients (``coeffs``, or :func:`taylor_coeffs` of $f$ to order ``n``) by Cauchy–Hadamard,

    $$\frac{1}{R} = \limsup_{k \to \infty} \lvert a_k\rvert^{1/k},$$

    read off the slope of $\log \lvert a_k\rvert$ (its upper envelope, so zero coefficients do not matter) over the
    second half. The result is ``inf`` when the coefficients fall faster than geometrically (an entire function)."""
    if poles is not None and len(np.atleast_1d(poles)):
        return float(np.min(np.abs(np.asarray(poles, complex) - a)))
    c = np.abs(np.asarray(taylor_coeffs(f, a, n, real=False) if coeffs is None else coeffs, complex))
    m = len(c)
    if m < 12:
        raise ValueError("convergence_radius: need a dozen coefficients or more")
    top = c.max() or 1.0
    with np.errstate(divide="ignore"):
        lg = np.log(np.maximum(c, 1e-300 * top))
    w = 4  # upper envelope over windows of 4 (zero patterns of period ≤ 4)
    env = np.array([lg[k:k + w].max() for k in range(m - w + 1)])
    ks = np.arange(len(env))
    if not np.isfinite(env).all() or env[-1] < np.log(top) - 600:
        return float("inf")
    third = len(env) // 3
    s1 = np.polyfit(ks[third:2 * third], env[third:2 * third], 1)[0]
    s2 = np.polyfit(ks[2 * third:], env[2 * third:], 1)[0]
    if s2 < s1 - 0.12 or s2 < -np.log(1e4):
        return float("inf")
    # log |a_k| ≈ α + β log k − k log R: the algebraic factor k^β (a pole's order, a logarithm) kept apart
    k = ks[third:] + 1.0
    A = np.c_[np.ones_like(k), np.log(k), k]
    sol = np.linalg.lstsq(A, env[third:], rcond=None)[0]
    return float(np.exp(-sol[2]))


class TaylorSeries:
    """Taylor polynomials of a function drawn against it, with the interval of convergence shaded, as a drawing
    function.

    On the plot ``P`` it draws $f$ (ink), the Taylor polynomial $T_n$ at ``a`` (sky), the interval of convergence
    $(a - R, a + R)$ shaded with its ends dashed (lilac), a dot at $(a, f(a))$ and the order as a readout
    (``readout``: True for the top left, (x, y) or False).

    ``ts.order`` is a Value: ``ts.to(n)`` changes the order, the new terms joining one after another (their
    coefficients lerp in, so $T$ moves smoothly from one order to the next). ``R`` is the radius (default: from
    ``poles`` when given, else :func:`convergence_radius`); ``inf`` shades nothing. ``ts.tex(n)`` is $T_n$ as LaTeX,
    for an equation that follows along (for example with TransformMatchingTex)."""

    def __init__(self, P, f, a: float = 0.0, order: float = 0, n_max: int = 40, R: float | None = None, poles=None,
                 curve=True, interval: bool = True, readout=True, size: float = 10.0, width: float = 2.0):
        self.P, self.f, self.a = P, f, float(a)
        self.coeffs = taylor_coeffs(f, self.a, n_max)
        self.poles = None if poles is None else np.atleast_1d(np.asarray(poles, complex))
        if R is None:
            try:
                R = convergence_radius(f, self.a, poles=self.poles)
            except ValueError:
                R = float("inf")
        self.R = float(R)
        self.order = Value(float(order))
        self.curve, self.interval, self.readout, self.size, self.width = curve, interval, readout, size, width
        self._runs = None
        self.__name__ = "TaylorSeries"

    def to(self, n: float, ease=None) -> Animation:
        """Animate the order gliding to ``n``."""
        if n > len(self.coeffs) - 1:
            raise ValueError(f"order {n} beyond n_max = {len(self.coeffs) - 1}")
        return self.order.to(float(n), ease)

    def weights(self, s: float | None = None) -> np.ndarray:
        r"""Each coefficient's weight at order ``s`` (fractional between orders): 1 up to $\lfloor s\rfloor$, the next
        one $s - \lfloor s\rfloor$."""
        s = float(self.order()) if s is None else float(s)
        k = np.arange(len(self.coeffs))
        w = np.clip(s - k + 1, 0.0, 1.0)
        w[0] = 1.0
        return w

    def poly(self, s: float | None = None):
        """$T_s$ as a function of numpy arrays, real or complex (Horner on $x - a$)."""
        c = self.coeffs * self.weights(s)
        last = int(np.flatnonzero(c)[-1]) if np.any(c) else 0
        c = c[: last + 1]
        a = self.a

        def T(x):
            x = np.asarray(x)
            u = (x if np.iscomplexobj(x) else x.astype(float)) - a
            y = np.full(u.shape, c[-1], dtype=u.dtype)
            for ck in c[-2::-1]:
                y = y * u + ck
            return y
        return T

    def tex(self, n: int, terms: int = 4, var: str = "x", max_den: int = 1000) -> str:
        """$T_n$ as LaTeX: the nonzero terms (exact fractions where they are), ``terms`` of them, then an ellipsis."""
        from fractions import Fraction
        out = []
        u = var if self.a == 0 else rf"({var} {'-' if self.a > 0 else '+'} {abs(self.a):g})"
        for k, c in enumerate(self.coeffs[: int(n) + 1]):
            if abs(c) < 1e-13:
                continue
            fr = Fraction(c).limit_denominator(max_den)
            exact = abs(float(fr) - c) < 1e-12 * max(1.0, abs(c))
            mag = abs(fr) if exact else abs(c)
            if exact and mag.denominator != 1:
                num = "" if (mag.numerator == 1 and k) else str(mag.numerator)
                body = rf"\frac{{{num or 1}}}{{{mag.denominator}}}" if k == 0 or num else rf"\frac{{1}}{{{mag.denominator}}}"
            elif exact:
                body = "" if (mag == 1 and k) else str(mag.numerator)
            else:
                body = f"{mag:.3g}"
            pw = "" if k == 0 else (u if k == 1 else f"{u}^{{{k}}}")
            sign = "-" if c < 0 else "+"
            out.append((sign, body + pw))
            if len(out) > terms:
                break
        if not out:
            return "0"
        more = len(out) > terms
        out = out[:terms]
        s = ("-" if out[0][0] == "-" else "") + out[0][1]
        for sign, body in out[1:]:
            s += f" {sign} {body}"
        return s + (r" + \cdots" if more else "")

    def __call__(self):
        t = T()
        P = self.P
        box = _box(P)
        a, R = self.a, self.R
        if self.interval and np.isfinite(R):
            lo, hi = max(box[0], float(P.X(a - R))), min(box[2], float(P.X(a + R)))
            if hi > lo:
                _draw.rect(lo, box[1], hi - lo, box[3] - box[1], fill=t.sky, stroke=None, opacity=9)
            edges = [[(xx, box[1]), (xx, box[3])] for xx in (float(P.X(a - R)), float(P.X(a + R)))
                     if box[0] <= xx <= box[2]]
            _stroke(edges, t.lilac, 1.0, dash=[4, 3], opacity=80)
        if self.curve is not False:
            if self._runs is None:
                self._runs = _runs(P, self.f)
            _stroke(self._runs, t.ink if self.curve is True else self.curve, 1.5)
        s = float(self.order())
        _stroke(_runs(P, self.poly(s)), t.sky, self.width)
        fa = float(_f(self.f, a))
        px, py = float(P.X(a)), float(P.Y(fa))
        if box[0] <= px <= box[2] and box[1] <= py <= box[3]:
            _draw.dots([(px, py)], 3.0, t.ink)
        if self.readout:
            from ..anim.timeline import decimal
            rx, ry = (P.x0 + 6, P.y0 + self.size * 1.5) if self.readout is True else self.readout
            decimal(round(s), rx, ry, self.size, 0, t.sky, prefix=r"$n = $")


# ---------------------------------------------------------------- integrals
_GL: dict = {}


def _gl(n):
    if n not in _GL:
        _GL[n] = np.polynomial.legendre.leggauss(n)
    return _GL[n]


def integrate(f, a: float, b: float, tol: float = 1e-12, max_depth: int = 50) -> float:
    r"""Integrate a function over an interval by adaptive Gauss–Legendre quadrature.

    Returns $\int_a^b f(x)\,dx$ (``f`` takes numpy arrays). Every interval is handled at once in numpy, each split in
    two until its 20-point and 10-point rules agree to ``tol`` (relative to the whole). Smooth integrands take one
    level; kinks and steps are found by splitting."""
    a, b = float(a), float(b)
    if a == b:
        return 0.0
    sign = 1.0
    if b < a:
        a, b, sign = b, a, -1.0
    x10, w10 = _gl(10)
    x20, w20 = _gl(20)
    lo, hi = np.array([a]), np.array([b])
    total = 0.0
    for _ in range(max_depth):
        m, r = (lo + hi) / 2, (hi - lo) / 2
        g20 = (_f(f, m[:, None] + r[:, None] * x20) * w20).sum(1) * r
        g10 = (_f(f, m[:, None] + r[:, None] * x10) * w10).sum(1) * r
        scale = max(abs(total) + np.abs(g20).sum(), 1e-300)
        done = np.abs(g20 - g10) <= tol * scale * (r / (b - a)) + 1e-300
        done |= r < 1e-14 * max(1.0, abs(a), abs(b))
        total += g20[done].sum()
        lo, hi, m = lo[~done], hi[~done], m[~done]
        if not len(lo):
            break
        lo, hi = np.r_[lo, m], np.r_[m, hi]
    else:
        m, r = (lo + hi) / 2, (hi - lo) / 2
        total += ((_f(f, m[:, None] + r[:, None] * x20) * w20).sum(1) * r).sum()
    return sign * float(total)


class Accumulation:
    r"""The fundamental theorem of calculus as a drawing function, showing the area under a graph and its running
    total.

    On the plot ``P`` it shades the signed area under $y = f(x)$ from ``a`` to $x$ (sky above the axis, violet
    below) with a line up to the graph at $x$. In the second plot ``panel`` it traces the accumulated area

    $$F(x) = F_0 + \int_a^x f(t)\,dt$$

    (``F0`` is $F_0$) from $a$ to $x$, with its tangent at $x$ (lilac) of slope $f(x)$: $F' = f$. A readout shows
    $F(x)$ (``readout``: True under the panel, (x, y) or False).

    ``acc.x`` is a Value: ``acc.sweep(x)`` animates it. ``acc.F(x)`` gives $F$ at any points (arrays too), exact to
    rounding: a precomputed table of cell integrals (8-point Gauss) plus the integral over the last part cell."""

    def __init__(self, P, f, a: float = 0.0, x: float | None = None, panel=None, F0: float = 0.0, curve=True,
                 readout=True, size: float = 10.0, cells: int = 1024, tangent: float = 26.0):
        self.P, self.f, self.a, self.panel, self.F0 = P, f, float(a), panel, float(F0)
        self.x = Value(self.a if x is None else float(x))
        self.curve, self.readout, self.size, self.tangent = curve, readout, size, tangent
        lo = min(P.xa, self.a, panel.xa if panel is not None else P.xa)
        hi = max(P.xb, self.a, panel.xb if panel is not None else P.xb)
        self._grid = np.linspace(lo, hi, cells + 1)
        xg, wg = _gl(8)
        m, r = (self._grid[:-1] + self._grid[1:]) / 2, (self._grid[1] - self._grid[0]) / 2
        cell = (_f(f, m[:, None] + r * xg) * wg).sum(1) * r
        self._cum = np.r_[0.0, np.cumsum(cell)]
        self._Fa = float(self._raw(np.array([self.a]))[0])
        self._runs = None
        self.__name__ = "Accumulation"

    def _raw(self, x):
        r"""$\int_{g_0}^x f$ with $g_0$ = ``grid[0]``, exact to rounding (table + Gauss on the part cell)."""
        x = np.asarray(x, float)
        g = self._grid
        i = np.clip(np.searchsorted(g, x, side="right") - 1, 0, len(g) - 2)
        xg, wg = _gl(8)
        left = g[i]
        m, r = (left + x) / 2, (x - left) / 2
        part = (_f(self.f, m[..., None] + r[..., None] * xg) * wg).sum(-1) * r
        return self._cum[i] + part

    def F(self, x):
        r"""$F(x) = F_0 + \int_a^x f(t)\,dt$ (numbers or arrays, inside the plots' x range)."""
        out = self._raw(x) - self._Fa + self.F0
        return float(out) if np.ndim(x) == 0 else out

    def sweep(self, x: float, ease=None) -> Animation:
        """Animate $x$ gliding to ``x``: the area grows (or shrinks) and $F$ is traced along."""
        return self.x.to(float(x), ease)

    def _area(self, P, lo, hi):
        """Polygons (pt) of the area between the graph and the axis over $[lo, hi]$: (above, below)."""
        if hi - lo <= 0:
            return [], []
        pieces = sample_function(self.f, lo, hi, P)
        ylo, yhi = P.ya - 0.05 * (P.yb - P.ya), P.yb + 0.05 * (P.yb - P.ya)
        up, down = [], []
        for xs, ys in pieces:
            if len(xs) < 2:
                continue
            # the exact crossings of the axis, so each side's polygon meets it cleanly
            s = np.sign(ys)
            k = np.flatnonzero(s[:-1] * s[1:] < 0)
            if len(k):
                xc = xs[k] - ys[k] * (xs[k + 1] - xs[k]) / (ys[k + 1] - ys[k])
                xs = np.insert(xs, k + 1, xc)
                ys = np.insert(ys, k + 1, 0.0)
            ys = np.clip(ys, ylo, yhi)
            base = float(P.Y(0.0))
            for side, out in ((np.maximum(ys, 0.0), up), (np.minimum(ys, 0.0), down)):
                if np.abs(side).max() <= 0:
                    continue
                pts = np.c_[P.X(xs), P.Y(side)]
                poly = np.vstack([pts, [[pts[-1, 0], base], [pts[0, 0], base]]])
                out.append(poly)
        return up, down

    def __call__(self):
        t = T()
        P = self.P
        x = float(self.x())
        a = self.a
        lo, hi = min(a, x), max(a, x)
        lo, hi = max(lo, P.xa), min(hi, P.xb)
        up, down = self._area(P, lo, hi)
        if up:
            _draw.multi(up, closed=True, fill=t.sky, stroke=None, opacity=42)
        if down:
            _draw.multi(down, closed=True, fill=t.violet, stroke=None, opacity=48)
        if self.curve is not False:
            if self._runs is None:
                self._runs = _runs(P, self.f)
            _stroke(self._runs, t.ink if self.curve is True else self.curve, 1.5)
        box = _box(P)
        fx = float(_f(self.f, x))
        if np.isfinite(fx):
            seg = clip_polyline(np.array([[P.X(x), P.Y(0.0)], [P.X(x), P.Y(fx)]]), box)
            _stroke(seg, t.soft, 1.0)
            px, py = float(P.X(x)), float(P.Y(fx))
            if box[0] <= px <= box[2] and box[1] <= py <= box[3]:
                _draw.dots([(px, py)], 3.0, t.ink)
        if self.panel is not None:
            self._panel(x, fx)

    def _panel(self, x, fx):
        t = T()
        Q = self.panel
        box = _box(Q)
        a = self.a
        n = int(abs(float(Q.X(x)) - float(Q.X(a))) / 1.5) + 2
        xs = np.linspace(a, x, n)
        Fs = self.F(xs)
        if n >= 2:
            pts = np.c_[Q.X(xs), Q.Y(np.clip(Fs, Q.ya - 10 * (Q.yb - Q.ya), Q.yb + 10 * (Q.yb - Q.ya)))]
            _stroke(clip_polyline(pts, box), t.sky, 2.0)
        Fx = float(Fs[-1])
        px, py = float(Q.X(x)), float(Q.Y(Fx))
        if np.isfinite(fx) and box[0] <= px <= box[2] and box[1] <= py <= box[3]:
            # the tangent of slope f(x), a fixed length on screen
            sxp, syp = Q.w / (Q.xb - Q.xa), Q.h / (Q.yb - Q.ya)
            d = np.array([sxp, -syp * fx])
            d *= self.tangent / np.linalg.norm(d)
            seg = clip_polyline(np.array([[px - d[0], py - d[1]], [px + d[0], py + d[1]]]), box)
            _stroke(seg, t.lilac, 1.6)
            _draw.dots([(px, py)], 3.0, t.ink)
        if self.readout:
            from ..anim.timeline import decimal
            rx, ry = (Q.x0, Q.y0 + Q.h + self.size * 1.6) if self.readout is True else self.readout
            decimal(Fx, rx, ry, self.size, 2, t.sky, prefix=r"$F(x) = $")


# ---------------------------------------------------------------- Darboux sums
def _cell_bounds(f, a, b, n, samples: int = 48):
    """inf and sup of f on each of the n cells of $[a, b]$: dense samples (the ends included) and a second, finer look
    round the extreme sample of each cell."""
    e = np.linspace(a, b, n + 1)
    t = np.linspace(0.0, 1.0, samples + 1)
    X = e[:-1, None] + (e[1:] - e[:-1])[:, None] * t
    Y = _f(f, X)
    out = []
    for pick in (np.argmin, np.argmax):
        j = pick(Y, axis=1)
        jl, jr = np.clip(j - 1, 0, samples), np.clip(j + 1, 0, samples)
        rows = np.arange(n)
        xl, xr = X[rows, jl], X[rows, jr]
        tt = np.linspace(0.0, 1.0, 33)
        Z = _f(f, xl[:, None] + (xr - xl)[:, None] * tt)
        both = np.c_[Y, Z]
        out.append(both.min(1) if pick is np.argmin else both.max(1))
    return out[0], out[1]


def darboux(f, a: float, b: float, n: int, samples: int = 48) -> tuple:
    r"""Compute the lower and upper Darboux sums of a function over equal cells of an interval.

    Returns (lower, upper) over $n$ equal cells of $[a, b]$, from the infimum and supremum of $f$ on each cell (found
    by sampling and a finer look round the extremes). They bracket the integral,

    $$L \le \int_a^b f \le U,$$

    and meet as $n$ grows when $f$ is integrable."""
    lo, hi = _cell_bounds(f, float(a), float(b), int(n), samples)
    w = (float(b) - float(a)) / int(n)
    return float(lo.sum() * w), float(hi.sum() * w)


class Darboux:
    """Lower and upper Darboux sums of a function drawn as rectangles on a plot, as a drawing function.

    On the plot ``P`` it draws, over $[a, b]$, the upper rectangles (violet, the supremum on each cell) behind the
    lower ones (sky, the infimum), so what is left of the violet is $U - L$; the graph on top; and a readout of $L$
    and $U$ (``readout``: True for the top left, (x, y) or False). The rectangles are
    :meth:`~splinx.draw.Plot.riemann`'s, keyed by the first partition's cell they lie in (``"lower3"``, …), so a
    :class:`~splinx.anim.timeline.Transform` between two of them splits each cell into its parts.

    ``D.refine(times=1)`` is an animation in which every cell splits in two (``times`` times over), each half's
    height gliding from the whole cell's to its own; $L$ rises and $U$ falls."""

    def __init__(self, P, f, a: float, b: float, n: int = 2, curve=True, readout=True, size: float = 10.0,
                 which: str = "both", samples: int = 48):
        self.P, self.f, self.a, self.b, self.n0 = P, f, float(a), float(b), int(n)
        self.level = Value(0.0)
        self._target = 0.0
        self.curve, self.readout, self.size, self.which, self.samples = curve, readout, size, which, samples
        self._levels: dict = {}
        self._runs = None
        self.__name__ = "Darboux"

    def bounds(self, level: int):
        r"""(inf, sup) per cell at ``level`` ($n_0 \cdot 2^{\text{level}}$ cells)."""
        got = self._levels.get(level)
        if got is None:
            got = self._levels[level] = _cell_bounds(self.f, self.a, self.b, self.n0 * 2 ** level, self.samples)
        return got

    def sums(self, level: float | None = None) -> tuple:
        """($L$, $U$) at a level (default: now, rounded down)."""
        k = int(np.floor(float(self.level()) if level is None else level) + 1e-9)
        lo, hi = self.bounds(k)
        w = (self.b - self.a) / (self.n0 * 2 ** k)
        return float(lo.sum() * w), float(hi.sum() * w)

    def refine(self, times: int = 1, ease=None) -> Animation:
        """Animate every cell splitting in two, ``times`` times over."""
        self._target += times
        return self.level.to(self._target, ease)

    def heights(self, s: float | None = None):
        """(n, inf heights, sup heights) drawn at level ``s`` (between levels the halves glide from the parent's height
        to their own)."""
        s = float(self.level()) if s is None else float(s)
        k = int(np.floor(s + 1e-9))
        u = s - k
        lo, hi = self.bounds(k)
        if u <= 1e-9:
            return self.n0 * 2 ** k, lo, hi
        clo, chi = self.bounds(k + 1)
        plo, phi = np.repeat(lo, 2), np.repeat(hi, 2)
        return self.n0 * 2 ** (k + 1), plo + u * (clo - plo), phi + u * (chi - phi)

    def __call__(self):
        t = T()
        P = self.P
        n, lo, hi = self.heights()
        w = (self.b - self.a) / n
        parent = lambda i: int(i * self.n0 // n)  # noqa: E731
        edge = 0.8 if n <= 64 else 0.0
        if self.which in ("both", "upper"):
            P.riemann(lambda xm: hi[int(np.clip(round((xm - self.a) / w - 0.5), 0, n - 1))], self.a, self.b, n,
                      "mid", col=t.violet, op=34, edge=t.violet, w=edge, key=lambda i: f"upper{parent(i)}")
        if self.which in ("both", "lower"):
            P.riemann(lambda xm: lo[int(np.clip(round((xm - self.a) / w - 0.5), 0, n - 1))], self.a, self.b, n,
                      "mid", col=t.sky, op=50, edge=t.sky, w=edge, key=lambda i: f"lower{parent(i)}")
        if self.curve is not False:
            if self._runs is None:
                self._runs = _runs(P, self.f)
            _stroke(self._runs, t.ink if self.curve is True else self.curve, 1.6)
        if self.readout:
            from ..anim.timeline import decimal
            rx, ry = (P.x0 + 6, P.y0 + self.size * 1.5) if self.readout is True else self.readout
            L, U = float(lo.sum() * w), float(hi.sum() * w)
            x = rx
            if self.which in ("both", "lower"):
                x += decimal(L, x, ry, self.size, 3, t.sky, prefix=r"$L = $") + self.size
            if self.which in ("both", "upper"):
                decimal(U, x, ry, self.size, 3, t.violet, prefix=r"$U = $")
