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
# Motion blur: (a) the open shutter and its m moments before the frame's time t; (b) a fast dot averaged over
# m = 2 and over m = its travel in pixels; (c) the edge of a moving opaque square on white: averaging straight
# colour pulls in the transparent black and draws a dark fringe, premultiplied averaging does not.
W, H = 1180, 400
with sx.doc("bg-me-blur", W, H):
    top = panel(0, 0, 380, H, "a", "The shutter and its moments", BLUE)
    p = Plot(40, top + 70, 300, 60, (-1.2, 0.15), (0, 1))
    sx.line(p.X(-1.2), p.Y(0), p.X(0.12), p.Y(0), stroke=DIM, width=1.2)
    for tk, name in ((-1, "t − Δt"), (0, "t")):
        sx.line(p.X(tk), p.Y(0) - 8, p.X(tk), p.Y(0) + 8, stroke=INK, width=1.6)
        note(name, float(p.X(tk)), float(p.Y(0)) + 46, 11.5, INK, anchor="center", weight="bold")
    sig, m = 0.5, 6
    sx.rect(p.X(-sig), p.Y(0) - 26, p.X(0) - p.X(-sig), 52, radius=6, fill=TINT[BLUE], stroke=BLUE, width=1)
    note("shutter open: σΔt", float(p.X(-sig / 2)), float(p.Y(0)) - 34, 11, BLUE, anchor="center", weight="bold")
    for j in range(m):
        tj = -sig * (1 - (j + 0.5) / m)
        point(float(p.X(tj)), float(p.Y(0)), BLUE, 4.6)
    tex(r"$t_j = t-\sigma\Delta t\left(1-\frac{j+\frac12}{m}\right)$", 190, top + 190, 14, INK, anchor="center")
    tex(r"$m=\mathrm{clamp}(\lceil \mathrm{travel}_{px}\rceil,\,2,\,m_{\max})$", 190, top + 240, 14, INK,
        anchor="center")
    note("still frame (travel < ½ px): m = 1, one render", 190, H - 24, 10.5, anchor="center")

    top = panel(394, 0, 400, H, "b", "A fast dot, 40 px in the open shutter", BLUE)
    for row, (mm, name) in enumerate(((2, "m = 2: two copies"), (40, "m = 40: one moment per pixel"))):
        y = top + 70 + row * 130
        x0 = 470
        for j in range(mm):
            x = x0 + 40 * 5.4 * (j + 0.5) / mm
            sx.circle(x, y, 22, fill=BLUE, stroke=None, opacity=100 / mm * (1.6 if mm == 2 else 2.2))
        note(name, 594, y + 52, 11, BLUE, anchor="center", weight="bold")
    note("copies at most a pixel apart: no visible steps", 594, H - 24, 10.5, anchor="center")

    top = panel(808, 0, 372, H, "c", "Averaging at a moving edge", BLUE)
    q = Plot(856, top + 30, 280, 210, (0, 1), (0.6, 1.02))
    q.axes((0, 0.5, 1), (0.6, 0.8, 1), r"$x$", r"$\mathrm{brightness}$", grid=False)
    x = np.linspace(0, 1, 400)
    cov = np.clip((x - 0.3) / 0.4, 0, 1)                  # share of moments the square covers the pixel
    obj, bg = 0.8, 1.0                                     # a light square on white
    # straight colour: transparent moments count as black, so the averaged colour darkens (cov·obj) while alpha is
    # cov; composited, the edge goes dark: cov·(cov·obj) + (1 − cov)·bg
    straight = cov * (cov * obj) + (1 - cov) * bg
    premul = cov * obj + (1 - cov) * bg
    q.curve(x, premul, BLUE, 2.8)
    q.curve(x, straight, RED, 2.4, dash=[5, 3])
    i = int(np.argmin(straight))
    note("straight: dark fringe", float(q.X(0.72)), float(q.Y(0.74)), 11, RED, weight="bold")
    note("premultiplied: clean ramp", float(q.X(0.03)), float(q.Y(0.64)), 11, BLUE, weight="bold")
    note("a transparent pixel adds nothing in premultiplied form", 994, H - 24, 10.5, anchor="center")
