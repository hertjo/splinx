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
# Depth in 3D, seen from the side (depth to the right, height up): (a) a label in front of a tall block's foot has
# a larger mean depth than the block, so sorting by depth draws it under the block; (b) the ray rule: walk from the
# label towards the viewer; (c) the slab test on that ray, one interval per axis.
W, H = 1180, 420
BOX = (np.array([120.0, 0.0]), np.array([200.0, 210.0]))      # (depth, height): lo, hi
VIEW = np.array([-0.82, 0.57])                                # towards the viewer (tilted camera)


def side(px, py, ox, oy, k=0.9):
    return ox + k * px, oy - k * py


def scene(ox, oy, p, col, mean=False):
    lo, hi = BOX
    a, b = side(lo[0], lo[1], ox, oy), side(hi[0], hi[1], ox, oy)
    sx.rect(a[0], b[1], b[0] - a[0], a[1] - b[1], radius=3, fill="#E9DED3", stroke="#B9A48E", width=1.4)
    sx.line(ox - 20, oy, ox + 300, oy, stroke=DIM, width=1)
    lp = side(*p, ox, oy)
    point(*lp, col, 6)
    if mean:
        c = side((lo[0] + hi[0]) / 2, (lo[1] + hi[1]) / 2, ox, oy)
        ring(*c, INK, 5)
        sx.line(lp[0], oy, lp[0], lp[1], stroke=col, width=1, dash=[3, 3])
        sx.line(c[0], oy, c[0], c[1], stroke=INK, width=1, dash=[3, 3])
    return lp


with sx.doc("bg-me-slab", W, H):
    top = panel(0, 0, 360, H, "a", "Mean depth gets it wrong", RED)
    P1 = np.array([95.0, 18.0])
    lp = scene(40, top + 270, P1, RED, mean=True)
    note("label", lp[0] - 8, lp[1] - 12, 11, RED, anchor="right", weight="bold")
    note("block's mean depth", 40 + 0.9 * 160, top + 296, 10.5, INK, anchor="center")
    note("smaller depth = nearer: the label (in front of the foot) is drawn", 180, H - 40, 10.5, anchor="center")
    note("after the block's middle, so a mean-depth sort hides it", 180, H - 24, 10.5, anchor="center")

    top = panel(374, 0, 390, H, "b", "The ray rule", BLUE)
    ox, oy = 430, top + 270
    lo, hi = BOX
    for p, col, name in ((np.array([95.0, 18.0]), GREEN, "in front: drawn after"),
                         (np.array([215.0, 60.0]), RED, "behind: drawn before")):
        lp = scene(ox, oy, p, col)
        sg = np.linspace(0, 125, 2)
        q = p[None, :] + sg[:, None] * VIEW[None, :]
        A, B = side(*q[0], ox, oy), side(*q[1], ox, oy)
        sx.arrow(A, B, col=col, w=1.8, head=7)
        note(name, lp[0] - 10 if col == GREEN else lp[0] + 10, oy + 20 if col == GREEN else lp[1] + 18, 10.5, col, anchor="right" if col == GREEN else "left", weight="bold")
    note("to the viewer ↖", ox + 10, top + 30, 10.5, DIM)
    note("hidden exactly when the ray towards the viewer", 569, H - 40, 10.5, anchor="center")
    note("enters the solid's box", 569, H - 24, 10.5, anchor="center")

    top = panel(778, 0, 402, H, "c", "The slab test on that ray", PLUM)
    p = np.array([215.0, 60.0])
    iv = []
    for k, name, col in ((0, "depth slab", ORANGE), (1, "height slab", GREEN)):
        a_, b_ = (lo[k] - p[k]) / VIEW[k], (hi[k] - p[k]) / VIEW[k]
        iv.append((min(a_, b_), max(a_, b_), name, col))
    sP = Plot(812, top + 40, 330, 150, (0, 300), (0, 3))
    for j, (a_, b_, name, col) in enumerate(iv):
        y = float(sP.Y(2.4 - j * 0.9))
        sx.line(sP.X(0), y, sP.X(300), y, stroke=GRID, width=1)
        sx.rect(sP.X(max(a_, 0)), y - 7, sP.X(min(b_, 300)) - sP.X(max(a_, 0)), 14, radius=7, fill=TINT[col],
                stroke=col, width=1.4)
        note(name, sP.X(0), y - 14, 10.5, col, weight="bold")
    lo_, hi_ = max(i[0] for i in iv), min(i[1] for i in iv)
    y = float(sP.Y(0.6))
    sx.line(sP.X(0), y, sP.X(300), y, stroke=GRID, width=1)
    if lo_ <= hi_:
        sx.rect(sP.X(lo_), y - 7, sP.X(hi_) - sP.X(lo_), 14, radius=7, fill=PLUM, stroke=None)
    note("both at once: the ray is inside the box", sP.X(0), y - 14, 10.5, PLUM, weight="bold")
    for v in (0, 100, 200, 300):
        note(str(v), sP.X(v), sP.y + sP.h + 18, 10, DIM, anchor="center")
    tex(r"$\sigma$ along $p+\sigma\mathbf{d}$", sP.X(150), sP.y + sP.h + 38, 12, DIM, anchor="center")
    tex(r"$a_k=\frac{\mathrm{lo}_k-p_k}{d_k},\ b_k=\frac{\mathrm{hi}_k-p_k}{d_k}$", 979, H - 58, 13, INK,
        anchor="center")
    tex(r"enters $\iff \max_k \min(a_k,b_k) \le \min_k \max(a_k,b_k)$", 979, H - 26, 13, INK, anchor="center")
