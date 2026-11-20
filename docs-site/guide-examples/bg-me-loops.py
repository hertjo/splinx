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
# loop(mode) after the last key: the keyed stretch (dark) and how each mode carries on past it.
W, H = 1180, 310
T0, T1 = 0.0, 1.0
KEYS = [(0.0, 0.0), (0.45, 1.0), (1.0, 0.55)]


def v(t):
    t = np.clip(t, T0, T1)
    out = np.empty_like(t)
    for i in range(len(KEYS) - 1):
        (ta, va), (tb, vb) = KEYS[i], KEYS[i + 1]
        m = (t >= ta) & (t <= tb)
        x = (t[m] - ta) / (tb - ta)
        out[m] = va + (vb - va) * ((3 * x * x - 2 * x ** 3) if i == 0 else x)   # smooth, then linear
    return out


D = T1 - T0
t = np.linspace(0, 3, 1201)
p_ = np.floor((t - T0) / D)
ph = (t - T0) - p_ * D
h = 1e-3
vel = (v(np.array([T1]))[0] - v(np.array([T1 - h]))[0]) / h
modes = [("cycle", v(T0 + ph), BLUE, (-0.3, 1.3)),
         ("pingpong", np.where(p_ % 2 == 0, v(T0 + ph), v(T1 - ph)), PLUM, (-0.3, 1.3)),
         ("offset", v(T0 + ph) + p_ * (v(np.array([T1]))[0] - v(np.array([T0]))[0]), GREEN, (-0.3, 1.9)),
         ("continue", np.where(t <= T1, v(t), v(np.array([T1]))[0] + vel * (t - T1)), ORANGE, (-1.3, 1.3))]

with sx.doc("bg-me-loops", W, H):
    pw = (W - 3 * 14) / 4
    for i, (name, val, col, yr) in enumerate(modes):
        x0 = i * (pw + 14)
        top = panel(x0, 0, pw, H - 30, "abcd"[i], f"loop('{name}')", col)
        p = Plot(x0 + 30, top + 20, pw - 56, 170, (0, 3), yr)
        p.axes((0, 1, 2, 3), (), r"$t$", None, zero=False)
        sx.rect(p.X(T0), p.y, p.X(T1) - p.X(T0), p.h, fill=TINT[col], stroke=None)
        m = t <= T1
        tt, vv = t[~m], val[~m]
        cut = np.where(np.abs(np.diff(vv)) > 0.2)[0]
        st = 0
        for e in list(cut) + [len(tt) - 1]:
            p.curve(tt[st:e + 1], vv[st:e + 1], col, 2.6)
            st = e + 1
        p.curve(t[m], val[m], INK, 2.8)
        for tk, vk in KEYS:
            ring(float(p.X(tk)), float(p.Y(vk)), INK, 4.4)
        for k in (1, 2):
            sx.line(p.X(k), p.y, p.X(k), p.y + p.h, stroke=FAINT, width=1, dash=[3, 3])
    note("shaded: the keys’ span [t0, t1];  p passes after it, φ the phase:  offset adds p·(v(t1) − v(t0)) so a walk "
         "travels;  continue extends the last velocity", W / 2, H - 6, 10.5, DIM, anchor="center")
