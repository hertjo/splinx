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
# Trim Path: (a) the window [s, e] of a closed path's length; (b) with an offset it wraps past the end and is drawn
# as two pieces in one stroke; (c) keying end from 0 to 100 % draws a path on at an even speed because the window is
# in length, not in the curve's parameter.
W, H = 1180, 400
th = np.linspace(0, 2 * math.pi, 1201)
r = 1 + 0.28 * np.sin(3 * th) + 0.12 * np.cos(5 * th)
blob = np.c_[r * np.cos(th), r * np.sin(th)]
seg = np.r_[0, np.cumsum(np.hypot(*np.diff(blob, axis=0).T))]
L = seg[-1]


def piece(a, b):
    m = (seg >= a * L) & (seg <= b * L)
    return blob[m]


def draw_trim(cx, cy, k, s, e, o, col):
    curve([(cx + k * x, cy - k * y) for x, y in blob], FAINT, 3)
    a, b = (s + o) % 1, (e + o) % 1
    parts = [(a, b)] if a <= b else [(a, 1), (0, b)]
    for u, v in parts:
        P = piece(u, v)
        curve([(cx + k * x, cy - k * y) for x, y in P], col, 5)
    for f, name in ((a, "s+o"), (b, "e+o")):
        i = int(np.searchsorted(seg, f * L)) % len(blob)
        x, y = blob[i]
        point(cx + k * x, cy - k * y, INK, 5)
        note(name, cx + k * x * 1.28, cy - k * y * 1.28 + 4, 11, INK, anchor="center", weight="bold")
    point(cx + k * blob[0, 0], cy - k * blob[0, 1], ORANGE, 4)
    return parts


with sx.doc("bg-me-trim", W, H):
    top = panel(0, 0, 330, H, "a", "Window s = 20 %, e = 65 %", TEAL)
    draw_trim(165, top + 150, 95, 0.20, 0.65, 0.0, TEAL)
    note("the path's start (orange); lengths, not parameters", 165, H - 20, 10.5, anchor="center")

    top = panel(344, 0, 330, H, "b", "… turned by offset o = 0.5", TEAL)
    draw_trim(509, top + 150, 95, 0.20, 0.65, 0.5, TEAL)
    tex(r"$[s+o,\ e+o] \bmod 1$", 509, H - 40, 13, INK, anchor="center")
    note("runs past the end: two pieces, one stroke", 509, H - 20, 10.5, anchor="center")

    top = panel(688, 0, 492, H, "c", "end keyed 0 → 100 %: equal steps of length", TEAL)
    sp_t = np.linspace(0, 1, 1601)
    path = np.c_[260 * sp_t, 70 * np.sin(sp_t * 3 * math.pi) * (1 - 0.5 * sp_t)]
    sl = np.r_[0, np.cumsum(np.hypot(*np.diff(path, axis=0).T))]
    for row in range(5):
        f = (row + 1) / 5
        y = top + 26 + row * 62
        ox = 790
        curve([(ox + x, y - y_ * 0.32) for x, y_ in path], FAINT, 2.4)
        m = sl <= f * sl[-1]
        curve([(ox + x, y - y_ * 0.32) for x, y_ in path[m]], TEAL, 3.4)
        x, y_ = path[m][-1]
        point(ox + x, y - y_ * 0.32, TEAL, 4.4)
        note(f"end = {round(f * 100)} %", 776, y + 4, 10.5, DIM, anchor="right")
    note("each row adds the same length on the page", 934, H - 20, 10.5, anchor="center")
