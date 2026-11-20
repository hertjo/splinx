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
# Deterministic noise: (a) random lattice values blended linearly (kinks) and with the fade (smooth); (b) the fade
# and its first two derivatives, all flat at the ends; (c) octaves at doubling frequency and halving amplitude and
# their sum, which stays inside the geometric bound.
W, H = 1180, 420


def h64(x):
    x = (x + 0x9E3779B97F4A7C15) & 0xFFFFFFFFFFFFFFFF
    x = ((x ^ (x >> 30)) * 0xBF58476D1CE4E5B9) & 0xFFFFFFFFFFFFFFFF
    x = ((x ^ (x >> 27)) * 0x94D049BB133111EB) & 0xFFFFFFFFFFFFFFFF
    return x ^ (x >> 31)


def g(k, seed=7):
    return (h64((int(k) * 0x632BE59BD9B4E019 + seed) & 0xFFFFFFFFFFFFFFFF) >> 11) / 2 ** 53 * 2 - 1


def fade(u):
    return 6 * u ** 5 - 15 * u ** 4 + 10 * u ** 3


def noise(x, seed=7, f=fade):
    k = np.floor(x)
    a = np.array([g(v, seed) for v in k])
    b = np.array([g(v + 1, seed) for v in k])
    return a + (b - a) * f(x - k)


with sx.doc("bg-me-noise", W, H):
    top = panel(0, 0, 400, H, "a", "Value noise: random heights, blended")
    p = Plot(46, top + 30, 320, 230, (0, 6), (-1.1, 1.1))
    p.axes(range(7), (-1, 0, 1), r"$x$", r"$n$")
    x = np.linspace(0, 6, 1201)
    p.curve(x, noise(x, f=lambda u: u), FAINT, 2.0)
    p.curve(x, noise(x), BLUE, 2.8)
    for k in range(7):
        p.point(k, g(k), ORANGE, 4.8)
    sx.line(60, H - 54, 80, H - 54, stroke=FAINT, width=2.4)
    note("linear blend: kinks at every point", 86, H - 50, 11)
    sx.line(60, H - 32, 80, H - 32, stroke=BLUE, width=2.8)
    note("fade blend: smooth through every point", 86, H - 28, 11, BLUE, weight="bold")

    top = panel(414, 0, 360, H, "b", "The fade and its derivatives", PLUM)
    q = Plot(466, top + 30, 270, 230, (0, 1), (-6.2, 6.2))
    q.axes((0, 0.5, 1), (-6, -3, 0, 3, 6), r"$u$", None)
    u = np.linspace(0, 1, 301)
    q.curve(u, fade(u), PLUM, 2.8)
    q.curve(u, 30 * u ** 2 * (u - 1) ** 2, ORANGE, 2.2)
    q.curve(u, 60 * u * (2 * u - 1) * (u - 1), GREEN, 2.2)
    for v in (0, 1):
        q.point(v, 0, INK, 4.2)
    tex(r"$f=6u^5-15u^4+10u^3$", 600, H - 74, 12.5, PLUM, anchor="center")
    tex(r"$f'=30u^2(u-1)^2$", 530, H - 48, 12.5, ORANGE, anchor="center")
    tex(r"$f''=60u(2u-1)(u-1)$", 680, H - 48, 12.5, GREEN, anchor="center")
    note("f′ = f″ = 0 at both ends: velocity and acceleration continue across", 594, H - 22, 10.5, anchor="center")

    top = panel(788, 0, 392, H, "c", "Octaves of wiggle(1, amp, 4, ½)", GREEN)
    t = np.linspace(0, 4, 1601)
    amp = 1.0
    octs = [amp * 0.5 ** k * noise(t * 2 ** k + 0.37 * k, seed=11 + k) for k in range(4)]
    cols = [BLUE, PLUM, ORANGE, GOLD]
    for k in range(4):
        r = Plot(840, top + 14 + k * 38, 300, 30, (0, 4), (-1, 1))
        sx.line(r.x, r.Y(0), r.x + r.w, r.Y(0), stroke=GRID, width=0.8)
        r.curve(t, octs[k], cols[k], 1.8)
        note(f"k={k}", 834, float(r.Y(0)) + 4, 10, cols[k], anchor="right", weight="bold")
    s = Plot(840, top + 186, 300, 120, (0, 4), (-2.1, 2.1))
    bound = amp * (1 - 0.5 ** 4) / (1 - 0.5)
    sx.rect(s.x, s.Y(bound), s.w, s.Y(-bound) - s.Y(bound), fill=TINT[GREEN], stroke=None)
    sx.line(s.x, s.Y(0), s.x + s.w, s.Y(0), stroke=GRID, width=0.8)
    s.curve(t, sum(octs), GREEN, 2.4)
    for b in (bound, -bound):
        sx.line(s.x, s.Y(b), s.x + s.w, s.Y(b), stroke=GREEN, width=1, dash=[4, 3])
    note("sum", 834, float(s.Y(0)) + 4, 10, GREEN, anchor="right", weight="bold")
    tex(r"$|w|\le \mathrm{amp}\,\frac{1-\mathrm{mult}^K}{1-\mathrm{mult}} = 1.875$", 984, H - 18, 12.5, GREEN,
        anchor="center")
