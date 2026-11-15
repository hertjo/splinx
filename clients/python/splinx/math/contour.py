r"""Contour integrals in the complex plane, with residues, winding numbers and an animation of the integral
building up along the contour.

This module computes and shows the central objects of the residue theorem. Integrals round closed curves use the
trapezoid rule, which is exponentially accurate for analytic integrands; residues come from small circles and
winding numbers from the angle swept. :class:`ContourIntegral` walks a contour on a
:class:`~splinx.draw.Plot` while the partial integral is drawn in a second plot, and deforms the contour to show
the value jumping as it crosses a pole. It pairs with :mod:`~splinx.math.conformal` and
:mod:`~splinx.math.domain`.

    sm.contour_integral(lambda z: np.exp(z) / z**2, sm.circle_contour(0, 1))   # 2 pi i
    sm.residue(lambda z: 1 / (z**2 + 1), 1j)                                   # -i/2
    sm.winding_number(pts, 0.3 + 0.1j)                                         # an int
    C = sm.ContourIntegral(P, f, sm.circle_contour(0, 1), panel=Q)            # partial integral traced in Q
    sx.add(C); sx.play(C.trace()); sx.play(C.deform(1.0))                      # ends at the residue sum, jumps at poles

A contour is a function $\gamma(t)$, $t \in [0, 1]$ (numpy arrays of $t$ in, complex out), closed when
$\gamma(0) = \gamma(1)$. Give its derivative $\gamma'$ as the attribute ``d`` of the function (the helpers do), or it is
found spectrally (closed) or by differences (open). On a closed curve the trapezoid rule with $n$ even steps converges
exponentially for analytic integrands: the error falls like $\rho^{-n}$, with $\rho > 1$ set by the nearest singularity
to the curve, so a few hundred points give machine precision.
"""
from __future__ import annotations

import numpy as np

from .. import draw as _draw
from ..anim.timeline import Animation, Value
from .theme import T

__all__ = ["contour_integral", "residue", "winding_number", "circle_contour", "ellipse_contour", "ContourIntegral"]


# ---------------------------------------------------------------- contours
def circle_contour(c=0j, r: float = 1.0, turns: int = 1):
    r"""A circle as a contour, with its derivative attached.

    The contour is $\gamma(t) = c + r\, e^{2\pi i \cdot \mathrm{turns} \cdot t}$, counter-clockwise (``turns`` $< 0$:
    clockwise), with its derivative attached as ``d``."""
    c = complex(c)

    def g(t):
        return c + r * np.exp(2j * np.pi * turns * np.asarray(t, float))
    g.d = lambda t: 2j * np.pi * turns * r * np.exp(2j * np.pi * turns * np.asarray(t, float))
    g.closed = True
    return g


def ellipse_contour(c=0j, a: float = 1.0, b: float = 0.6, angle: float = 0.0):
    r"""An ellipse as a contour, with its derivative attached.

    The contour is $\gamma(t) = c + e^{i\theta}(a \cos 2\pi t + i b \sin 2\pi t)$ with $\theta$ = ``angle``,
    counter-clockwise, with its derivative attached as ``d``."""
    c, rot = complex(c), np.exp(1j * angle)

    def g(t):
        th = 2 * np.pi * np.asarray(t, float)
        return c + rot * (a * np.cos(th) + 1j * b * np.sin(th))
    g.d = lambda t: rot * 2 * np.pi * (-a * np.sin(2 * np.pi * np.asarray(t, float))
                                       + 1j * b * np.cos(2 * np.pi * np.asarray(t, float)))
    g.closed = True
    return g


def _is_closed(gamma) -> bool:
    c = getattr(gamma, "closed", None)
    if c is not None:
        return bool(c)
    a, b = gamma(np.array([0.0, 1.0]))
    return abs(a - b) < 1e-12 * max(1.0, abs(a))


def _derivative(gamma, t, closed):
    d = getattr(gamma, "d", None)
    if d is not None:
        return np.asarray(d(t), complex)
    z = np.asarray(gamma(t), complex)
    n = len(t)
    if closed:  # spectral: exact for trigonometric polynomials, exponentially accurate for smooth curves
        k = np.fft.fftfreq(n, 1.0 / n)
        if n % 2 == 0:
            k[n // 2] = 0
        return np.fft.ifft(np.fft.fft(z) * 2j * np.pi * k)
    return np.gradient(z, t, edge_order=2)


# ---------------------------------------------------------------- numbers
def contour_integral(f, gamma, n: int = 256, closed: bool | None = None) -> complex:
    r"""Integrate a complex function along a contour, closed or open, or along a polyline.

    Returns $\oint f(z)\,dz$ along ``gamma`` (see the module docs). Closed contours use the trapezoid rule on $n$
    even steps (exponential convergence); open ones Gauss–Legendre with $n$ nodes. ``gamma`` may also be a polyline
    (a complex array): the exact integral of $f$ along its straight pieces by Gauss–Legendre on each."""
    if not callable(gamma):
        p = np.asarray(gamma, complex)
        x, w = np.polynomial.legendre.leggauss(24)
        a, b = p[:-1, None], p[1:, None]
        z = (a + b) / 2 + (b - a) / 2 * x[None]
        return complex(np.sum(f(z) * w[None] * (b - a) / 2))
    closed = _is_closed(gamma) if closed is None else closed
    if closed:
        t = np.arange(n) / n
        z, dz = np.asarray(gamma(t), complex), _derivative(gamma, t, True)
        with np.errstate(all="ignore"):
            return complex(np.mean(f(z) * dz))
    x, w = np.polynomial.legendre.leggauss(n)
    t = (x + 1) / 2
    z = np.asarray(gamma(t), complex)
    d = getattr(gamma, "d", None)
    if d is not None:
        dz = np.asarray(d(t), complex)
    else:  # γ′ from its Chebyshev interpolant (exponentially accurate for a smooth path)
        from numpy.polynomial import chebyshev as ch
        m = max(n, 32)
        xc = np.cos(np.pi * (np.arange(m) + 0.5) / m)
        c = ch.chebfit(xc, np.asarray(gamma((xc + 1) / 2), complex), m - 1)
        dz = 2 * ch.chebval(x, ch.chebder(c))
    return complex(np.sum(f(z) * dz * w) / 2)


def residue(f, z0, r: float | None = None, n: int = 128) -> complex:
    r"""Compute the residue of a function at a point from an integral round a small circle.

    Returns

    $$\operatorname{Res}(f, z_0) = \frac{1}{2\pi i} \oint_{\lvert z - z_0\rvert = r} f(z)\,dz$$

    by the trapezoid rule, with $r$ defaulting to $0.25 \max(1, \lvert z_0\rvert)$. The circle must leave every
    other singularity outside (an essential singularity at $z_0$ is fine)."""
    z0 = complex(z0)
    r = 0.25 * max(1.0, abs(z0)) if r is None else float(r)
    return contour_integral(f, circle_contour(z0, r), n) / (2j * np.pi)


def winding_number(gamma, z0, n: int = 512):
    """Count how many times a closed curve winds counter-clockwise round each given point.

    ``gamma`` is a function of $t$ or a polyline (closed or not: the last point joins the first). The angle swept
    round each point ``z0`` is summed exactly piece by piece; the result is an int (an array for an array of points)."""
    if callable(gamma):
        p = np.asarray(gamma(np.arange(n) / n), complex)
    else:
        p = np.asarray(gamma, complex)
    q = np.r_[p, p[:1]]
    z0 = np.asarray(z0, complex)
    d = q[None, :] - z0.reshape(-1, 1)
    with np.errstate(all="ignore"):
        turn = np.angle(d[:, 1:] / d[:, :-1]).sum(1) / (2 * np.pi)
    out = np.round(turn).astype(int)
    return int(out[0]) if z0.ndim == 0 else out.reshape(z0.shape)


# ---------------------------------------------------------------- the animation
class ContourIntegral:
    r"""A contour integral traced on screen as the contour is walked, as a drawing function.

    On the plot ``P`` it draws the contour (faint, the walked part bright, a dot where the walk is) and the poles
    ``poles`` ringed (lilac, filled when inside). In the panel ``panel`` (a second plot: the plane of values) it draws
    the partial integral

    $$I(s) = \int_0^s f(\gamma(t))\, \gamma'(t)\,dt$$

    from 0 as the walk goes, ending at $2\pi i \sum \operatorname{Res}$ (ringed in advance when ``poles`` and their
    residues are known), with a readout of $I$ (``readout``: True, below the panel; or (x, y); False: none).

    ``contour`` is $\gamma(t)$ or a family $\gamma(t, \lambda)$ (``family=True``). ``C.trace()`` walks it ($s$ from 0
    to 1); ``C.deform(lam)`` moves $\lambda$: the end value stays put while no pole is crossed and jumps by
    $2\pi i \operatorname{Res}$ when the contour sweeps over one. ``residues`` are their values (default: computed
    with :func:`residue`)."""

    def __init__(self, P, f, contour, panel=None, poles=(), residues=None, family: bool = False, n: int = 600,
                 color: str | None = None, readout=True, size: float = 10.0, lam: float = 0.0):
        self.P, self.f, self.contour, self.panel, self.family = P, f, contour, panel, family
        self.poles = np.atleast_1d(np.asarray(poles, complex))
        self.res = (np.array([residue(f, p, r=0.25 * _gap(self.poles, k)) for k, p in enumerate(self.poles)])
                    if residues is None else np.atleast_1d(np.asarray(residues, complex)))
        self.n, self.color, self.readout, self.size = n, color, readout, size
        self.s = Value(0.0)
        self.lam = Value(lam)
        self.__name__ = "ContourIntegral"

    def trace(self, ease=None) -> Animation:
        """Walk the contour ($s$ from 0 to 1): the integral grows along it in the panel."""
        return self.s.to(1.0, ease)

    def deform(self, lam: float, ease=None) -> Animation:
        """Move the family's parameter to ``lam``."""
        return self.lam.to(float(lam), ease)

    def gamma(self, lam: float | None = None):
        lam = float(self.lam()) if lam is None else lam
        if not self.family:
            return self.contour
        g0 = self.contour

        def g(t):
            return g0(t, lam)
        d = getattr(g0, "d", None)
        if d is not None:
            g.d = lambda t: d(t, lam)
        g.closed = True
        return g

    def samples(self, lam: float | None = None):
        r"""($t$, $\gamma(t)$, $I(t)$) on $n + 1$ points: the partial integrals by the trapezoid rule (spectral
        $\gamma'$ when closed)."""
        g = self.gamma(lam)
        n = self.n
        t = np.arange(n + 1) / n
        z = np.asarray(g(t), complex)
        closed = _is_closed(g)
        dz = _derivative(g, t[:-1], closed) if closed else _derivative(g, t, False)
        if closed:
            dz = np.r_[dz, dz[:1]]
        with np.errstate(all="ignore"):
            h = f_ = np.asarray(self.f(z), complex) * dz
        f_ = np.where(np.isfinite(h), h, 0)
        I = np.r_[0, np.cumsum((f_[1:] + f_[:-1]) / 2) / n]
        return t, z, I

    def inside(self, lam: float | None = None) -> np.ndarray:
        """Winding number of the contour round each pole."""
        if not len(self.poles):
            return np.zeros(0, int)
        g = self.gamma(lam)
        return np.atleast_1d(winding_number(g, self.poles, n=self.n))

    def expected(self, lam: float | None = None) -> complex:
        r"""What the walk ends at: $2\pi i \sum_k w_k \operatorname{Res}_k$, with $w_k$ the winding number round pole
        $k$."""
        return complex(2j * np.pi * np.sum(self.inside(lam) * self.res)) if len(self.poles) else 0j

    def __call__(self):
        t = T()
        col = self.color or t.sky
        s = float(self.s())
        P = self.P
        tt, z, I = self.samples()
        box = (P.x0, P.y0, P.x0 + P.w, P.y0 + P.h)
        from .sampling import clip_polyline
        pts = np.c_[P.X(z.real), P.Y(z.imag)]
        runs = clip_polyline(pts, box)
        if runs:
            _draw.multi(runs, stroke=col, width=1.2, fill=None, opacity=35)
        k = int(round(s * self.n))
        if k >= 1:
            walked = clip_polyline(pts[:k + 1], box)
            if walked:
                _draw.multi(walked, stroke=col, width=2.2, fill=None)
        wn = self.inside()
        for p, w in zip(self.poles, wn):
            x, y = float(P.X(p.real)), float(P.Y(p.imag))
            if w != 0:
                _draw.dots([(x, y)], 4.2, t.lilac, opacity=90)
            _draw.circle(x, y, 6.5, fill=None, stroke=t.lilac, width=1.1, opacity=90)
        if 0 < s:
            q = pts[min(k, self.n)]
            _draw.dots([(float(q[0]), float(q[1]))], 3.2, t.ink)
        if self.panel is not None:
            self._draw_panel(I, k, s)

    def _draw_panel(self, I, k, s):
        t = T()
        Q = self.panel
        box = (Q.x0, Q.y0, Q.x0 + Q.w, Q.y0 + Q.h)
        from .sampling import clip_polyline
        # the axes of the value plane
        segs = []
        if Q.xa < 0 < Q.xb:
            segs.append([(float(Q.X(0)), Q.y0), (float(Q.X(0)), Q.y0 + Q.h)])
        if Q.ya < 0 < Q.yb:
            segs.append([(Q.x0, float(Q.Y(0))), (Q.x0 + Q.w, float(Q.Y(0)))])
        if segs:
            _draw.multi(segs, stroke=t.axis, width=0.8, fill=None, opacity=60)
        e = self.expected()
        if len(self.poles):
            ex, ey = float(Q.X(e.real)), float(Q.Y(e.imag))
            if box[0] <= ex <= box[2] and box[1] <= ey <= box[3]:
                _draw.circle(ex, ey, 6.0, fill=None, stroke=t.lilac, width=1.2, opacity=90)
        if s <= 0 or k < 1:
            return
        big = 1e3 * max(Q.xb - Q.xa, Q.yb - Q.ya)
        J = I[:k + 1]
        with np.errstate(all="ignore"):
            J = np.where(np.abs(J) > big, J / np.abs(J) * big, J)
        pts = np.c_[Q.X(J.real), Q.Y(J.imag)]
        runs = clip_polyline(pts, box)
        if runs:
            _draw.multi(runs, stroke=self.color or t.sky, width=1.8, fill=None)
        v = I[k]
        if box[0] <= Q.X(v.real) <= box[2] and box[1] <= Q.Y(v.imag) <= box[3]:
            _draw.dots([(float(Q.X(v.real)), float(Q.Y(v.imag)))], 3.2, t.ink)
        if self.readout:
            from ..anim.timeline import decimal
            x, y = (Q.x0, Q.y0 + Q.h + self.size * 1.6) if self.readout is True else self.readout
            w = decimal(v.real, x, y, self.size, 2, t.soft, prefix=r"$I = $")
            sign = "+" if v.imag >= 0 else "-"
            decimal(abs(v.imag), x + w, y, self.size, 2, t.soft, prefix=rf"$\,{sign}\,$", suffix=r"$\,i$")


def _gap(poles, k):
    """Half the distance from pole k to the nearest other pole (1 when it is alone)."""
    if len(poles) < 2:
        return 1.0
    d = np.abs(poles - poles[k])
    d[k] = np.inf
    return float(min(1.0, d.min() / 2))
