import math

import numpy as np

from splinx import draw as sx

# The motion engine's figures share one look: soft panels, thin axes, thick curves, white-ringed points.
INK, DIM, FAINT, GRID = "#16143C", "#62667E", "#C9CCDA", "#E6E8EF"
BLUE, ORANGE, GREEN, PLUM, TEAL, RED, GOLD = "#3B5BDB", "#E8590C", "#2B8A3E", "#7048E8", "#0C8599", "#E03131", "#F59F00"
TINT = {BLUE: "#E7ECFD", ORANGE: "#FDEDE3", GREEN: "#E6F4E9", PLUM: "#EFEAFD", TEAL: "#E1F3F5", RED: "#FCE7E7",
        GOLD: "#FEF3DC", INK: "#EEEEF4"}
PANEL, WHITE = "#F6F6F9", "#FFFFFF"
MONO = "JetBrains Mono"


def panel(x, y, w, h, tag, title, col=INK):
    """A soft card with a lettered title; returns the inner top (where drawing starts)."""
    sx.rect(x, y, w, h, radius=12, fill=PANEL, stroke=None)
    sx.circle(x + 22, y + 22, 10, fill=col, stroke=None)
    sx.text(tag, x + 22, y + 26, 10.5, WHITE, anchor="center", weight="bold")
    sx.text(title, x + 40, y + 27, 13, INK, weight="bold")
    return y + 46


def note(s, x, y, size=11, col=DIM, anchor="left", weight="regular"):
    sx.text(s, x, y, size, col, anchor=anchor, weight=weight)


def tex(s, x, y, size=13, col=INK, anchor="left", valign="baseline"):
    return sx.tex(s, x, y, size, color=col, anchor=anchor, valign=valign)


def point(x, y, col=BLUE, r=4.2):
    sx.circle(x, y, r, fill=col, stroke=WHITE, width=1.6)


def ring(x, y, col=ORANGE, r=5.5):
    sx.circle(x, y, r, fill=WHITE, stroke=col, width=1.8)


def curve(P, col=BLUE, w=2.4, dash=None, closed=False, fill=None):
    P = [(float(a), float(b)) for a, b in P]
    sx.poly(P, closed=closed, stroke=col, width=w, dash=dash, fill=fill)


class Plot:
    """Maps data (u, v) into the page box (x, y, w, h), v up."""

    def __init__(self, x, y, w, h, xr, yr):
        self.x, self.y, self.w, self.h, self.xr, self.yr = x, y, w, h, xr, yr

    def X(self, u):
        return self.x + (np.asarray(u, float) - self.xr[0]) / (self.xr[1] - self.xr[0]) * self.w

    def Y(self, v):
        return self.y + self.h - (np.asarray(v, float) - self.yr[0]) / (self.yr[1] - self.yr[0]) * self.h

    def P(self, u, v):
        return list(zip(self.X(u), self.Y(v)))

    def axes(self, xt=(), yt=(), xl=None, yl=None, grid=True, xfmt="{:g}", yfmt="{:g}", size=10.5, zero=True):
        for u in xt:
            if grid:
                sx.line(self.X(u), self.y, self.X(u), self.y + self.h, stroke=GRID, width=0.8)
            note(xfmt.format(u) if isinstance(xfmt, str) else xfmt(u), self.X(u), self.y + self.h + 16, size,
                 anchor="center")
        for v in yt:
            if grid:
                sx.line(self.x, self.Y(v), self.x + self.w, self.Y(v), stroke=GRID, width=0.8)
            note(yfmt.format(v) if isinstance(yfmt, str) else yfmt(v), self.x - 8, self.Y(v) + 4, size,
                 anchor="right")
        y0 = self.Y(0) if zero and self.yr[0] < 0 < self.yr[1] else self.y + self.h
        sx.line(self.x, y0, self.x + self.w, y0, stroke=DIM, width=1.0)
        sx.line(self.x, self.y, self.x, self.y + self.h, stroke=DIM, width=1.0)
        if xl:
            tex(xl, self.x + self.w + 6, y0 + 4, 12, DIM)
        if yl:
            tex(yl, self.x, self.y - 18, 12, DIM, anchor="center")

    def curve(self, u, v, col=BLUE, w=2.4, dash=None):
        curve(self.P(u, v), col, w, dash)

    def point(self, u, v, col=BLUE, r=4.2):
        point(float(self.X(u)), float(self.Y(v)), col, r)


def ease_smooth(x):
    return 3 * x * x - 2 * x ** 3
# A cubic-bezier ease: (a) the curve and its control points, read at x = 0.3; (b) Newton's steps finding the curve
# parameter u with x(u) = 0.3; (c) the smallest slope of x(u) over u for every (x1, x2): never negative inside the
# unit square, which is why x1 and x2 are clamped there; (d) a curve with x1 outside turning back in time.
W, H = 1180, 430
X1, Y1, X2, Y2 = 0.34, 1.56, 0.64, 1.0          # the overshooting "back" ease


def bx(u, a=X1, b=X2):
    return 3 * a * u * (1 - u) ** 2 + 3 * b * u * u * (1 - u) + u ** 3


def by(u):
    return 3 * Y1 * u * (1 - u) ** 2 + 3 * Y2 * u * u * (1 - u) + u ** 3


def dx(u, a=X1, b=X2):
    return 3 * a * (1 - u) ** 2 + 6 * (b - a) * u * (1 - u) + 3 * (1 - b) * u * u


u = np.linspace(0, 1, 241)
XQ = 0.3
with sx.doc("bg-me-bezier", W, H):
    # (a) ------------------------------------------------------------------------------------------------
    top = panel(0, 0, 286, H, "a", "cubic-bezier(.34, 1.56, .64, 1)")
    p = Plot(46, top + 40, 210, 230, (0, 1), (0, 1.6))
    p.axes((0, 0.5, 1), (0, 0.5, 1, 1.5), r"$x$", r"$y$")
    ctrl = [(0, 0), (X1, Y1), (X2, Y2), (1, 1)]
    curve(p.P(*zip(*ctrl)), FAINT, 1.4, dash=[4, 3])
    p.curve(bx(u), by(u), BLUE, 2.8)
    for i, (a, b) in enumerate(ctrl):
        ring(float(p.X(a)), float(p.Y(b)), PLUM, 4.6)
        off = {0: (8, -6), 1: (8, -6), 2: (0, 20), 3: (-6, -10)}[i]
        tex(rf"$P_{i}$", float(p.X(a)) + off[0], float(p.Y(b)) + off[1], 12, PLUM,
            anchor="center" if i == 2 else ("left" if i != 3 else "right"))
    uq = 0.3
    for _ in range(40):
        uq -= (bx(uq) - XQ) / dx(uq)
    yq = by(uq)
    sx.line(p.X(XQ), p.Y(0), p.X(XQ), p.Y(yq), stroke=ORANGE, width=1.4, dash=[4, 3])
    sx.line(p.X(0), p.Y(yq), p.X(XQ), p.Y(yq), stroke=ORANGE, width=1.4, dash=[4, 3])
    p.point(XQ, yq, ORANGE, 5)
    tex(rf"$e(0.3) = {yq:.3f}$", float(p.X(0.56)), float(p.Y(0.62)), 12, ORANGE)
    note("y may overshoot (the bounce);", 143, H - 40, 11, anchor="center")
    note("x, the time, may not go back", 143, H - 23, 11, anchor="center")

    # (b) ------------------------------------------------------------------------------------------------
    NA, NB, NX = 0.8, 0.05, 0.75
    top = panel(300, 0, 286, H, "b", "Newton: x(u) = 0.75")
    q = Plot(346, top + 40, 210, 220, (0.6, 1.0), (0.4, 1.0))
    q.axes((0.6, 0.8, 1.0), (0.4, 0.75, 1.0), r"$u$", r"$x(u)$")
    uu = np.linspace(0.6, 1.0, 161)
    q.curve(uu, bx(uu, NA, NB), BLUE, 2.8)
    sx.line(q.X(0.6), q.Y(NX), q.X(1.0), q.Y(NX), stroke=ORANGE, width=1.3, dash=[5, 3])
    us = [NX]
    for _ in range(6):
        us.append(us[-1] - (bx(us[-1], NA, NB) - NX) / dx(us[-1], NA, NB))
    for k in range(3):
        a_, b_ = us[k], us[k + 1]
        sx.line(q.X(a_), q.Y(0.4), q.X(a_), q.Y(bx(a_, NA, NB)), stroke=FAINT, width=1, dash=[3, 3])
        curve([(q.X(a_), q.Y(bx(a_, NA, NB))), (q.X(b_), q.Y(NX))], GREEN, 1.6)
        sx.line(q.X(b_), q.Y(NX), q.X(b_), q.Y(bx(b_, NA, NB)), stroke=GREEN, width=1, dash=[2, 2])
        q.point(a_, bx(a_, NA, NB), GREEN, 4.4)
        tex(rf"$u_{k}$", float(q.X(a_)) - 3, float(q.Y(0.4)) - 8, 11.5, GREEN, anchor="right")
    q.point(us[-1], NX, ORANGE, 5)
    note("x1 = .8, x2 = .05; tangent lines step", 443, top + 296, 10.5, DIM, anchor="center")
    errs = [abs(bx(v, NA, NB) - NX) for v in us[:6]]
    for k, e in enumerate(errs):
        col = GREEN if k else DIM
        note(f"u{k}", 330 + (k % 3) * 86, H - 52 + (k // 3) * 18, 10.5, col, weight="bold")
        note(f"{e:.0e}".replace("e-0", "e−").replace("e-", "e−"), 348 + (k % 3) * 86, H - 52 + (k // 3) * 18, 10.5, col)
    note("error |x(u) − x| per step: it squares", 443, H - 70, 10.5, INK, anchor="center", weight="bold")

    # (c) ------------------------------------------------------------------------------------------------
    top = panel(600, 0, 286, H, "c", "Smallest slope of x(u)", BLUE)
    r = Plot(650, top + 40, 210, 210, (-0.6, 1.6), (-0.6, 1.6))
    n = 160
    a = np.linspace(-0.6, 1.6, n)
    A, B = np.meshgrid(a, a[::-1])
    us = np.linspace(0, 1, 101)[:, None, None]
    m = (3 * A * (1 - us) ** 2 + 6 * (B - A) * us * (1 - us) + 3 * (1 - B) * us * us).min(axis=0)
    blue, red, wht = np.array([59, 91, 219]), np.array([224, 49, 49]), np.array([246, 246, 249])
    k = np.clip(m / 1.0, -1, 1)[..., None]
    rgb = np.where(k >= 0, wht + (blue - wht) * (0.15 + 0.6 * k), wht + (red - wht) * (0.25 + 0.6 * -k))
    rgb = np.where(np.abs(m)[..., None] < 0.012, np.array([22, 20, 60]), rgb)
    sx.image(rgb.astype(np.uint8), r.x, r.y, r.w, r.h, smooth=True)
    r.axes((0, 1), (0, 1), r"$x_1$", r"$x_2$", grid=False, zero=False)
    sx.rect(r.X(0), r.Y(1), r.X(1) - r.X(0), r.Y(0) - r.Y(1), stroke=INK, width=2, fill=None)
    note("x1, x2 in [0, 1]:", 755, H - 56, 11, BLUE, anchor="center", weight="bold")
    note("min x′ ≥ 0, never back in time", 755, H - 40, 11, BLUE, anchor="center")
    note("outside: x′ < 0 somewhere", 755, H - 22, 11, RED, anchor="center")
    r.point(1.5, -0.3, RED, 4.6)

    # (d) ------------------------------------------------------------------------------------------------
    top = panel(900, 0, 280, H, "d", "x1 = 1.5, x2 = −0.3", RED)
    d = Plot(946, top + 40, 200, 230, (0, 1), (-0.05, 1.05))
    d.axes((0, 0.5, 1), (0, 0.5, 1), r"$u$", r"$x(u)$")
    xb = bx(u, 1.5, -0.3)
    d.curve(u, bx(u, 1.0, 0.0), BLUE, 2.2, dash=[5, 4])
    d.curve(u, xb, RED, 2.8)
    i0, i1 = np.argmax(xb), np.argmin(np.where(u > u[np.argmax(xb)], xb, 9))
    d.point(u[i0], xb[i0], RED, 4.6)
    d.point(u[i1], xb[i1], RED, 4.6)
    note("x falls here: the ease", 1040, H - 56, 11, RED, anchor="center", weight="bold")
    note("would run time backwards", 1040, H - 40, 11, RED, anchor="center")
    note("dashed: clamped to (1, 0)", 1040, H - 22, 11, BLUE, anchor="center")
