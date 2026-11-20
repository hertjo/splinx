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
# T = M(d) M(c) R(−θ) S M(−c), read right to left: each step applied to a small house, the previous stage ghosted.
W, H = 1180, 330
HOUSE = np.array([(-22, 16), (22, 16), (22, -6), (0, -24), (-22, -6)], float)   # page coords, y down
C = np.array([52.0, 30.0])          # the rest-bounds centre, from the page origin
REST = HOUSE + C
TH, SX_, SY_ = math.radians(30), 1.35, 0.8
D = np.array([34.0, 22.0])


def rot(P, a):              # R(−θ) on a y-down page: counter-clockwise on screen for positive θ
    c, s = math.cos(a), math.sin(a)
    return np.c_[P[:, 0] * c + P[:, 1] * s, -P[:, 0] * s + P[:, 1] * c]


stages = [REST]
stages.append(stages[-1] - C)
stages.append(stages[-1] * np.array([SX_, SY_]))
stages.append(rot(stages[-1], TH))
stages.append(stages[-1] + C)
stages.append(stages[-1] + D)
labels = [("rest pose", r"$P$"), ("1  move the centre to 0", r"$M(-c)$"), ("2  scale there", r"$S(s_x, s_y)$"),
          ("3  turn there", r"$R(-\theta)$"), ("4  move back", r"$M(c)$"), ("5  the offset", r"$M(d)$")]
cols = [DIM, PLUM, ORANGE, GREEN, PLUM, BLUE]

with sx.doc("bg-me-transform", W, H):
    pw = (W - 5 * 12) / 6
    for i in range(6):
        x0 = i * (pw + 12)
        sx.rect(x0, 0, pw, H - 56, radius=12, fill=PANEL, stroke=None)
        note(labels[i][0], x0 + 14, 26, 11.5, INK, weight="bold")
        ox, oy = x0 + 52, 116                     # the page origin of this little canvas
        gx0, gx1, gy0, gy1 = x0 + 12, x0 + pw - 12, 44, H - 100
        for gx in np.arange(ox - 40, gx1, 16):
            if gx >= gx0:
                sx.line(gx, gy0, gx, gy1, stroke=GRID, width=0.6)
        for gy in np.arange(oy - 64, gy1, 16):
            if gy >= gy0:
                sx.line(gx0, gy, gx1, gy, stroke=GRID, width=0.6)
        sx.line(gx0, oy, gx1, oy, stroke=FAINT, width=1.2)
        sx.line(ox, gy0, ox, gy1, stroke=FAINT, width=1.2)
        point(ox, oy, INK, 3.2)
        if i:
            curve([(ox + a, oy + b) for a, b in stages[i - 1]], FAINT, 1.4, dash=[3, 3], closed=True)
        P = stages[i]
        curve([(ox + a, oy + b) for a, b in P], cols[i], 2.4, closed=True, fill=TINT.get(cols[i], "#EEEEF4"))
        cen = P.mean(axis=0)
        door = P[0] + (P[1] - P[0]) * 0.42
        point(ox + door[0], oy + door[1], cols[i], 3.4)
        if i in (0, 4, 5):
            ring(ox + C[0] + (D[0] if i == 5 else 0), oy + C[1] + (D[1] if i == 5 else 0), INK, 3.6)
        tex(labels[i][1], x0 + pw / 2, H - 76, 15, cols[i], anchor="center")
        if i < 5:
            note("→", x0 + pw + 6, (H - 56) / 2 + 4, 13, DIM, anchor="center", weight="bold")
    tex(r"$T = M(d)\; M(c)\; R(-\theta)\; S(s\,s_x,\ s\,s_y)\; M(-c)$", W / 2, H - 22, 17, INK, anchor="center")
    note("read right to left · ring: the centre c · page y points down, so R(−θ) turns counter-clockwise on screen",
         W / 2, H - 4, 10.5, DIM, anchor="center")
