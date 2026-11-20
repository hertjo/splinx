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
# Parents: (a) three nulls, each turning about the previous one's tip — the tip draws a Fourier sum; (b) a moon
# parented to a planet parented to a sun: its world path W = T_planet T_moon is a looping epicycloid.
W, H = 1100, 420
R_ = [64.0, 30.0, 15.0]
OM = [1.0, -3.0, 5.0]
PH = [0.0, 0.6, 1.2]


def tip(t):
    z = 0j
    pts = [0j]
    for r, w, f in zip(R_, OM, PH):
        z = z + r * np.exp(1j * (w * t + f))
        pts.append(z)
    return pts


with sx.doc("bg-me-parents", W, H):
    top = panel(0, 0, 540, H, "a", "A chain of turning parents", PLUM)
    cx, cy = 200, top + 160
    ts = np.linspace(0, 2 * math.pi, 900)
    path = np.array([tip(t)[-1] for t in ts])
    curve(list(zip(cx + path.real, cy - path.imag)), PLUM, 2.4)
    t0 = 0.9
    arms = tip(t0)
    cols = [BLUE, ORANGE, GREEN]
    for k in range(3):
        a, b = arms[k], arms[k + 1]
        sx.circle(cx + a.real, cy - a.imag, R_[k], fill=None, stroke=FAINT, width=1, dash=[3, 3])
        curve([(cx + a.real, cy - a.imag), (cx + b.real, cy - b.imag)], cols[k], 3)
        point(cx + a.real, cy - a.imag, cols[k], 4.2)
    point(cx + arms[-1].real, cy - arms[-1].imag, PLUM, 5.4)
    tex(r"$z(t)=\sum_k r_k\,e^{i(\omega_k t+\varphi_k)}$", 420, top + 60, 15, INK, anchor="center")
    for k in range(3):
        y = top + 110 + k * 30
        sx.line(360, y - 4, 384, y - 4, stroke=cols[k], width=3)
        tex(rf"$r_{k + 1}={R_[k]:g},\ \omega_{k + 1}={OM[k]:+g}$", 392, y, 12.5, cols[k])
    note("each null is the parent of the next;", 420, top + 230, 11, anchor="center")
    note("their turns add as rotating vectors", 420, top + 246, 11, anchor="center")
    note("ω: turns per cycle (1, −3, 5 give a 4-fold star)", 270, H - 20, 11, DIM, anchor="center")

    top = panel(556, 0, 544, H, "b", "Sun → planet → moon", BLUE)
    cx, cy = 760, top + 170
    ts = np.linspace(0, 2 * math.pi, 1200)
    planet = 110 * np.exp(1j * ts)
    moon = planet + 34 * np.exp(1j * 9 * ts)
    sx.circle(cx, cy, 110, fill=None, stroke=FAINT, width=1.2, dash=[4, 3])
    curve(list(zip(cx + moon.real, cy - moon.imag)), BLUE, 1.8)
    sx.circle(cx, cy, 15, fill=GOLD, stroke=None)
    k = 130
    pz, mz = planet[k], moon[k]
    sx.circle(cx + pz.real, cy - pz.imag, 34, fill=None, stroke=ORANGE, width=1, dash=[3, 3])
    sx.circle(cx + pz.real, cy - pz.imag, 9, fill=ORANGE, stroke=WHITE, width=1.6)
    point(cx + mz.real, cy - mz.imag, BLUE, 5.2)
    for j, (col, name) in enumerate(((GOLD, "sun"), (ORANGE, "planet: circles the sun"), (BLUE, "moon: circles the planet"))):
        sx.circle(940, top + 238 + j * 22, 6, fill=col, stroke=None)
        note(name, 954, top + 242 + j * 22, 11, INK)
    tex(r"$W_{\mathrm{moon}} = T_{\mathrm{planet}}\,T_{\mathrm{moon}}$", 1010, top + 118, 15, INK, anchor="center")
    note("the moon only circles its parent;", 1010, top + 160, 11, anchor="center")
    note("composed up the chain it loops", 1010, top + 176, 11, anchor="center")
    note("round the sun: 9 loops a year", 1010, top + 192, 11, anchor="center")
    note("a parent at rest adds the identity", 828, H - 20, 11, DIM, anchor="center")
