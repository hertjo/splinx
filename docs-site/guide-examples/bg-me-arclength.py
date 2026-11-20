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
# Following a path: (a) equal steps of the Bézier parameter bunch on the curve, equal steps of arc length do not;
# (b) the arc length ℓ(τ) and its inverse lookup; (c) the heading on a spiral, wrapped by atan2 and unwrapped.
W, H = 1180, 410
B = np.array([(0, 0), (4, -20), (150, 330), (240, 0)], float)


def bez(u):
    u = np.asarray(u)[:, None]
    return (1 - u) ** 3 * B[0] + 3 * (1 - u) ** 2 * u * B[1] + 3 * (1 - u) * u * u * B[2] + u ** 3 * B[3]


uu = np.linspace(0, 1, 4001)
pts = bez(uu)
seg = np.r_[0, np.cumsum(np.hypot(*np.diff(pts, axis=0).T))]
L = seg[-1]

with sx.doc("bg-me-arclength", W, H):
    top = panel(0, 0, 400, H, "a", "Parameter steps vs length steps")
    for r, (name, col) in enumerate((("equal steps in u", ORANGE), ("equal steps in length", BLUE))):
        ox, oy = 80, top + 40 + r * 160
        curve(list(zip(ox + pts[:, 0], oy + pts[:, 1] * 0.42)), FAINT, 2.2)
        if r == 0:
            us = np.linspace(0, 1, 17)
        else:
            us = np.interp(np.linspace(0, L, 17), seg, uu)
        for p in bez(us):
            point(ox + p[0], oy + p[1] * 0.42, col, 4.4)
        note(name, 200, oy + 80, 11.5, col, anchor="center", weight="bold")
    note("Along = s puts the object at length s·L", 200, H - 18, 11, anchor="center")

    top = panel(414, 0, 370, H, "b", "Arc length and its inverse", BLUE)
    p = Plot(470, top + 30, 270, 250, (0, 1), (0, L))
    p.axes((0, 0.5, 1), (0, round(L / 2), round(L)), r"$\tau$", r"$\ell(\tau)$")
    p.curve(uu, seg, BLUE, 2.8)
    s = 0.62
    tau = float(np.interp(s * L, seg, uu))
    sx.line(p.X(0), p.Y(s * L), p.X(tau), p.Y(s * L), stroke=ORANGE, width=1.4, dash=[4, 3])
    sx.arrow((float(p.X(tau)), float(p.Y(s * L))), (float(p.X(tau)), float(p.Y(0))), col=ORANGE, w=1.4, head=6)
    p.point(tau, s * L, ORANGE, 5)
    tex(r"$sL$", float(p.X(0)) + 8, float(p.Y(s * L)) - 6, 12.5, ORANGE)
    tex(r"$\tau=\ell^{-1}(sL)$", float(p.X(tau)) - 8, float(p.Y(0)) - 10, 12.5, ORANGE, anchor="right")
    tex(r"$\ell(\tau)=\int_0^{\tau}\lVert\gamma'(\sigma)\rVert\,d\sigma$", 600, H - 44, 13, INK, anchor="center")
    note("flattened once; each frame a binary search", 600, H - 18, 11, anchor="center")

    top = panel(798, 0, 382, H, "c", "Heading on a spiral", GREEN)
    th = np.linspace(0.3, 6 * math.pi, 1600)
    rr = 4 + 5.2 * th
    sp = np.c_[rr * np.cos(th), rr * np.sin(th)]
    ox, oy = 900, top + 110
    curve(list(zip(ox + sp[:, 0] * 0.95, oy - sp[:, 1] * 0.95)), GREEN, 2)
    d = np.gradient(sp, axis=0)
    raw = np.arctan2(d[:, 1], d[:, 0])
    unw = np.unwrap(raw)
    q = Plot(1034, top + 22, 120, 170, (0, 1), (-math.pi, unw.max()))
    sx.line(q.X(0), q.Y(0), q.X(1), q.Y(0), stroke=GRID, width=0.8)
    f = np.linspace(0, 1, len(raw))
    q.curve(f, unw, GREEN, 2.4)
    br = np.where(np.abs(np.diff(raw)) > 3)[0]
    st = 0
    for e in list(br) + [len(raw) - 1]:
        q.curve(f[st:e + 1], raw[st:e + 1], RED, 1.8)
        st = e + 1
    sx.line(q.x, q.y, q.x, q.y + q.h, stroke=DIM, width=1)
    note("angle", 1030, top + 16, 10.5, DIM, anchor="right")
    note("along the spiral →", 1094, float(q.Y(-math.pi)) + 34, 10, DIM, anchor="center")
    note("unwrapped", 1094, top + 16, 10.5, GREEN, anchor="center", weight="bold")
    note("atan2 jumps 2π", 1094, float(q.Y(-math.pi)) + 18, 10.5, RED, anchor="center", weight="bold")
    p2 = Plot(830, top + 240, 320, 80, (0, 1), (0, 1))
    tex(r"$\Delta\phi_k \leftarrow \Delta\phi_k - 2\pi\,\mathrm{round}\!\left(\tfrac{\Delta\phi_k}{2\pi}\right)$",
        989, top + 268, 13, INK, anchor="center")
    note("each step reduced to (−π, π], then summed:", 989, top + 300, 11, anchor="center")
    note("three full turns, no jump", 989, top + 316, 11, anchor="center")
    note("the object turns smoothly round and round", 989, H - 18, 11, DIM, anchor="center")
