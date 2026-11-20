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
# Lottie export samples every frame, then writes the fewest keys that redraw the same frames: a smooth move
# (one cubic key covers it), a hold, then a wiggle (no ease fits: a hold key at every frame).
W, H = 1180, 380
fps, n = 30, 91
t = np.arange(n) / fps


def smooth(x):
    return 3 * x * x - 2 * x ** 3


def hsh(k):
    return math.sin(k * 12.9898 + 4.1) * 43758.5453 % 1


val = np.empty(n)
for i, tt in enumerate(t):
    if tt <= 1.0:
        val[i] = 40 + 120 * smooth(tt / 1.0)
    elif tt <= 1.6:
        val[i] = 160
    else:
        k = (tt - 1.6) * 6
        a, b = hsh(math.floor(k)), hsh(math.floor(k) + 1)
        u = k - math.floor(k)
        val[i] = 160 + 26 * (2 * (a + (b - a) * (6 * u ** 5 - 15 * u ** 4 + 10 * u ** 3)) - 1)

with sx.doc("bg-me-lottie", W, H):
    top = panel(0, 0, W, H, "a", "91 sampled frames → 2 keys and a hold, then a key per frame where nothing fits",
                ORANGE)
    p = Plot(70, top + 24, 1060, 230, (0, 3), (20, 200))
    p.axes((0, 0.5, 1, 1.5, 2, 2.5, 3), (40, 100, 160), r"$t\,(\mathrm{s})$", r"$x$")
    tol = 0.5
    zones = [(0, 1.0, BLUE, "one cubic ease: every frame within tolerance"), (1.0, 1.6, GREEN, "hold"),
             (1.6, 3.0, ORANGE, "wiggle: a hold key at each frame")]
    for a, b, col, name in zones:
        sx.rect(p.X(a), p.y, p.X(b) - p.X(a), p.h, fill=TINT[col], stroke=None)
        note(name, float(p.X((a + b) / 2)), p.y + 16, 10.5, col, anchor="center", weight="bold")
    tt = np.linspace(0, 1, 200)
    p.curve(tt, 40 + 120 * smooth(tt), BLUE, 2.4)
    p.curve([1.0, 1.6], [160, 160], GREEN, 2.4)
    for i in range(n):
        p.point(t[i], val[i], INK, 2.6)
    for tk, vk, col in ((0, 40, BLUE), (1.0, 160, GREEN), (1.6, 160, ORANGE)):
        x, y = float(p.X(tk)), float(p.Y(vk))
        sx.poly([(x, y - 7), (x + 7, y), (x, y + 7), (x - 7, y)], closed=True, fill=col, stroke=WHITE, width=1.4)
    for i in range(n):
        if t[i] > 1.6:
            x, y = float(p.X(t[i])), float(p.Y(val[i]))
            sx.poly([(x, y - 4), (x + 4, y), (x, y + 4), (x - 4, y)], closed=True, fill=ORANGE, stroke=None)
    note("dots: the frames Splinx evaluates;  diamonds: the keys written;  a span is accepted only if every frame of "
         "it, evaluated as a player does with values rounded as written, is within tolerance", W / 2, H - 20, 10.5,
         DIM, anchor="center")
