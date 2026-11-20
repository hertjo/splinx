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
# Clip clocks: the clip's own time τ against document time t for four instances, and below, what each instance
# shows at six moments (a clip that grows a bar over D = 1 s).
W, H = 1180, 430
D = 1.0
t = np.linspace(0, 3, 1501)
cases = [("offset 0.5, rate 1, hold", np.clip((t - 0.5) * 1, 0, D), BLUE, r"$\tau=\min(\max((t-t_0)r,0),D)$"),
         ("offset 0, rate 2, loop", np.mod((t - 0) * 2, D), GREEN, r"$\tau=(t-t_0)\,r \bmod D$"),
         ("offset 0, rate −1, loop", np.mod((t - 0) * -1, D), PLUM, r"Euclidean $\bmod$: backwards, still loops"),
         ("remap: play, freeze, reverse", np.interp(t, [0, 1, 1.8, 2.6, 3], [0, 1, 1, 0.2, 0.2]), ORANGE,
          r"piecewise-linear $t\mapsto\tau$")]

with sx.doc("bg-me-clips", W, H):
    pw = (W - 3 * 14) / 4
    for i, (name, tau, col, formula) in enumerate(cases):
        x0 = i * (pw + 14)
        top = panel(x0, 0, pw, H, "abcd"[i], name, col)
        p = Plot(x0 + 40, top + 22, pw - 70, 160, (0, 3), (0, D))
        p.axes((0, 1, 2, 3), (0, 1), r"$t$", r"$\tau$")
        jumps = np.where(np.abs(np.diff(tau)) > 0.5)[0]
        st = 0
        for e in list(jumps) + [len(t) - 1]:
            p.curve(t[st:e + 1], tau[st:e + 1], col, 2.8)
            st = e + 1
        tex(formula, x0 + pw / 2, top + 222, 11.5, col, anchor="center")
        # six moments: the instance draws its clip at τ (a bar that grows)
        for k, tt in enumerate((0.2, 0.65, 1.15, 1.6, 2.05, 2.85)):
            tv = float(np.interp(tt, t, tau))
            bx_, by_ = x0 + 22 + k * ((pw - 44) / 6), top + 258
            bw = (pw - 44) / 6 - 8
            sx.rect(bx_, by_, bw, 64, radius=4, fill=WHITE, stroke=FAINT, width=0.8)
            hh = 56 * tv / D
            sx.rect(bx_ + bw / 2 - 6, by_ + 60 - hh, 12, hh, radius=2, fill=col, stroke=None)
            note(f"{tt:g}", bx_ + bw / 2, by_ + 80, 9.5, DIM, anchor="center")
            p.point(tt, tv, col, 3.6)
        note("document time t", x0 + pw / 2, H - 16, 10, DIM, anchor="center")
