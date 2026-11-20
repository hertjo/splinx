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
# Eases: (a) the curves e(x), (b) their speed e'(x) — smooth starts and stops at zero speed —, (c) where a dot is at
# eleven equal steps of time: the spacing of the dots is the ease.
W, H = 1100, 400
EASES = [("linear", lambda x: x, lambda x: 0 * x + 1, DIM),
         ("smooth", lambda x: 3 * x * x - 2 * x ** 3, lambda x: 6 * x * (1 - x), BLUE),
         ("in", lambda x: x ** 3, lambda x: 3 * x * x, ORANGE),
         ("out", lambda x: 1 - (1 - x) ** 3, lambda x: 3 * (1 - x) ** 2, GREEN)]
x = np.linspace(0, 1, 161)

with sx.doc("bg-me-eases", W, H):
    top = panel(0, 0, 340, H, "a", "The ease  e(x)")
    p = Plot(56, top + 18, 250, 250, (0, 1), (0, 1))
    p.axes((0, 0.5, 1), (0, 0.5, 1), r"$x$", r"$e$")
    for name, e, _, col in EASES:
        p.curve(x, e(x), col, 2.6 if name == "smooth" else 2.0, dash=[5, 4] if name == "linear" else None)
    lx = 52
    for name, e, _, col in EASES:
        sx.line(lx, H - 26, lx + 16, H - 26, stroke=col, width=2.6)
        note(name, lx + 21, H - 22, 11, col, weight="bold")
        lx += 21 + sx.textw(name, 11) + 22

    top = panel(356, 0, 340, H, "b", "Its speed  e′(x)")
    q = Plot(412, top + 18, 250, 250, (0, 1), (0, 3))
    q.axes((0, 0.5, 1), (0, 1, 2, 3), r"$x$", r"$e'$", grid=False)
    for name, _, d, col in EASES:
        q.curve(x, d(x), col, 2.6 if name == "smooth" else 2.0, dash=[5, 4] if name == "linear" else None)
    for u in (0, 1):
        q.point(u, 0, BLUE, 5)
    tex(r"$e'_{\mathrm{smooth}}=6x(1-x)$", q.X(0.5), q.Y(2.25), 12.5, BLUE, anchor="center")
    note("zero speed at both ends: no jolt", q.X(0.5), H - 22, 11, BLUE, anchor="center", weight="bold")

    top = panel(712, 0, 388, H, "c", "Where the dot is, every 0.1 of the time")
    for r, (name, e, _, col) in enumerate(EASES):
        y = top + 34 + r * 76
        x0, x1 = 742, 1072
        sx.line(x0, y, x1, y, stroke=FAINT, width=2, cap="round")
        for k in range(11):
            u = float(e(k / 10))
            point(x0 + (x1 - x0) * u, y, col, 4.6)
        note(name, x0, y - 13, 11, col, weight="bold")
    note("equal time steps; the spacing is the speed", 906, H - 22, 11, DIM, anchor="center")
