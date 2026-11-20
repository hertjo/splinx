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
# Text animators: (a) the selector shapes over f; (b) a word whose letters rise by their amount, a triangle range
# sliding along it with the offset; (c) the high/low ease reshaping the amount.
W, H = 1180, 430
f = np.linspace(0, 1, 401)
g_ = 1 - np.abs(2 * f - 1)
SHAPES = [("square", np.ones_like(f), DIM), ("ramp up", f, BLUE), ("triangle", g_, ORANGE),
          ("round", np.sqrt(np.clip(1 - (2 * f - 1) ** 2, 0, 1)), GREEN), ("smooth", 3 * g_ ** 2 - 2 * g_ ** 3, PLUM)]


def ease(v, low, high):
    p1, p2 = (1 - low) / 3, 1 - (1 - high) / 3
    return 3 * (1 - v) ** 2 * v * p1 + 3 * (1 - v) * v * v * p2 + v ** 3


with sx.doc("bg-me-selectors", W, H):
    top = panel(0, 0, 360, H, "a", "Selector shapes", ORANGE)
    p = Plot(50, top + 28, 270, 220, (0, 1), (0, 1.08))
    p.axes((0, 0.5, 1), (0, 0.5, 1), r"$f$", r"$\mathrm{amount}$")
    for name, v, col in SHAPES:
        p.curve(f, v, col, 2.4 if name != "square" else 1.6, dash=[4, 3] if name == "square" else None)
    lx, ly = 40, H - 54
    for i, (name, _, col) in enumerate(SHAPES):
        x = lx + (i % 3) * 104
        y = ly + (i // 3) * 20
        sx.line(x, y - 4, x + 16, y - 4, stroke=col, width=2.6)
        note(name, x + 21, y, 10.5, col, weight="bold")

    top = panel(374, 0, 450, H, "b", "Triangle range sliding along a word", ORANGE)
    word = "MOTIONENGINE"
    n = len(word)
    c = (np.arange(n) + 0.5) / n
    for row, off in enumerate((-0.25, 0.15, 0.55)):
        s0, e0 = 0.0 + off, 0.5 + off
        ff = (c - s0) / (e0 - s0)
        amt = np.where((ff >= 0) & (ff <= 1), 1 - np.abs(2 * ff - 1), 0)
        y = top + 92 + row * 98
        x0, x1 = 410, 790
        sx.line(x0, y + 14, x1, y + 14, stroke=GRID, width=1)
        xs = x0 + c * (x1 - x0)
        a0 = x0 + max(math.floor(s0 * n) / n, 0) * (x1 - x0)          # snapped to letter boundaries
        a1 = x0 + min(math.ceil(e0 * n) / n, 1) * (x1 - x0)
        sx.rect(a0, y - 62, a1 - a0, 72, radius=4, fill=TINT[ORANGE], stroke=None)
        for i in range(n):
            sx.text(word[i], xs[i], y - 34 * amt[i], 19, ORANGE if amt[i] > 0 else INK, anchor="center",
                    weight="bold")
        tex(rf"$\mathrm{{offset}}={off:+.2f}$", x0, y + 30, 11, DIM)
    note("unit i measured at its centre (i + ½)/n; it rises by its amount", 599, H - 20, 10.5, anchor="center")

    top = panel(838, 0, 342, H, "c", "Ease high / low", ORANGE)
    q = Plot(884, top + 28, 250, 220, (0, 1), (0, 1))
    q.axes((0, 0.5, 1), (0, 0.5, 1), r"$v$", r"$\mathrm{ease}(v)$")
    for (lo, hi), col in (((0, 0), DIM), ((1, 0), BLUE), ((0, 1), GREEN), ((1, 1), PLUM), ((-1, -1), RED)):
        q.curve(f, ease(f, lo, hi), col, 2.4 if (lo, hi) != (0, 0) else 1.6, dash=[4, 3] if (lo, hi) == (0, 0) else None)
    combos = [("0, 0", DIM), ("low 1", BLUE), ("high 1", GREEN), ("1, 1", PLUM), ("−1, −1", RED)]
    for i, (name, col) in enumerate(combos):
        x = 862 + (i % 3) * 100
        y = H - 54 + (i // 3) * 20
        sx.line(x, y - 4, x + 16, y - 4, stroke=col, width=2.6)
        note(name, x + 21, y, 10.5, col, weight="bold")
