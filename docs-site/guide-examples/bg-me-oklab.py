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
# Colour keys mix in OKLab: (a) three key pairs mixed in sRGB (top strip) and in OKLab (bottom strip); (b) the
# perceived lightness L along the mix of the first pair: sRGB sags and bulges, OKLab runs straight.
W, H = 1100, 380


def lin(c):
    c = np.asarray(c, float)
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def gam(c):
    c = np.clip(c, 0, 1)
    return np.where(c <= 0.0031308, 12.92 * c, 1.055 * c ** (1 / 2.4) - 0.055)


M1 = np.array([[0.4122214708, 0.5363325363, 0.0514459929], [0.2119034982, 0.6806995451, 0.1073969566],
               [0.0883024619, 0.2817188376, 0.6299787005]])
M2 = np.array([[0.2104542553, 0.7936177850, -0.0040720468], [1.9779984951, -2.4285922050, 0.4505937099],
               [0.0259040371, 0.7827717662, -0.8086757660]])


def to_lab(rgb):
    return M2 @ np.cbrt(M1 @ lin(rgb))


def from_lab(lab):
    return gam(np.linalg.inv(M1) @ (np.linalg.inv(M2) @ lab) ** 3)


def hexrgb(h):
    return np.array([int(h[i:i + 2], 16) / 255 for i in (1, 3, 5)])


PAIRS = [("#0A1EFF", "#FFEE10"), ("#E03131", "#12B886"), ("#7048E8", "#FFFFFF")]
N = 240
ts = np.linspace(0, 1, N)
with sx.doc("bg-me-oklab", W, H):
    top = panel(0, 0, 640, H, "a", "The same two keys, mixed two ways")
    for r, (a, b) in enumerate(PAIRS):
        ca, cb = hexrgb(a), hexrgb(b)
        la, lb = to_lab(ca), to_lab(cb)
        srgb = np.array([ca + (cb - ca) * t for t in ts])
        ok = np.array([from_lab(la + (lb - la) * t) for t in ts])
        y = top + 12 + r * 104
        for k, (strip, name) in enumerate(((srgb, "sRGB"), (ok, "OKLab"))):
            img = (np.repeat(strip[None, :, :], 8, axis=0) * 255).astype(np.uint8)
            sx.rect(84, y + k * 40 - 1, 520, 34, radius=7, fill=WHITE, stroke=FAINT, width=0.8)
            sx.image(img, 85, y + k * 40, 518, 32, smooth=True)
            note(name, 74, y + k * 40 + 21, 11, ORANGE if k == 0 else BLUE, anchor="right", weight="bold")
    note("sRGB passes through dull, darker middles; OKLab keeps an even, clean change", 344, H - 18, 11,
         anchor="center")

    top = panel(656, 0, 444, H, "b", "Perceived lightness L, blue → yellow", BLUE)
    p = Plot(712, top + 26, 340, 230, (0, 1), (0.4, 1.0))
    p.axes((0, 0.5, 1), (0.4, 0.6, 0.8, 1.0), r"$t$", r"$L$", grid=False)
    ca, cb = hexrgb(PAIRS[0][0]), hexrgb(PAIRS[0][1])
    la, lb = to_lab(ca), to_lab(cb)
    Ls = [to_lab(ca + (cb - ca) * t)[0] for t in ts]
    Lo = [la[0] + (lb[0] - la[0]) * t for t in ts]
    p.curve(ts, Lo, BLUE, 2.8)
    p.curve(ts, Ls, ORANGE, 2.8)
    i = int(np.argmax(np.abs(np.array(Ls) - np.array(Lo))))
    sx.line(p.X(ts[i]), p.Y(Ls[i]), p.X(ts[i]), p.Y(Lo[i]), stroke=INK, width=1.2, dash=[3, 2])
    note(f"ΔL = {abs(Ls[i] - Lo[i]):.2f}", float(p.X(ts[i])) + 8, float(p.Y(Ls[i])) + 24, 11, INK, weight="bold")
    note("OKLab: straight", float(p.X(0.03)), float(p.Y(0.95)), 11, BLUE, weight="bold")
    note("sRGB", float(p.X(0.22)), float(p.Y(Ls[int(0.22 * N)])) + 22, 11, ORANGE, anchor="center", weight="bold")
    tex(r"$c(t) = c_a + (c_b - c_a)\,e(\cdot)$ per $L, a, b$", 878, H - 18, 12.5, INK, anchor="center")
