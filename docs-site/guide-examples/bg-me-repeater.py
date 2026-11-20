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
# A step repeat z ↦ c + a(z − c) + d with a = λe^{iθ}: (a) the copies all lie on one logarithmic spiral about the
# fixed point f = c + d/(1 − a); (b) the power a^s for real s glides copies along it — an animated offset.
W, H = 1180, 440
LAM, TH = 0.9, math.radians(26)
A = LAM * np.exp(1j * TH)
Cc = 0 + 0j
Dd = 70 + 10j
F = Cc + Dd / (1 - A)
Z0 = F + (-70 - 62j)    # the original's reference point (placed so the spiral fits the panel)
SQ = np.array([-15 - 10j, 15 - 10j, 15 + 10j, -15 + 10j])


def copy(s):
    return F + A ** s * (Z0 - F)


def shape(s):           # the original card mapped by the s-th power (about f)
    return F + A ** s * (Z0 + SQ - F)


with sx.doc("bg-me-repeater", W, H):
    top = panel(0, 0, 690, H, "a", "Copies of a step repeat", PLUM)
    k = 1.55
    ox, oy = 270 - k * F.real, top + 160 + k * F.imag

    def pg(z):
        return (ox + k * z.real, oy - k * z.imag)

    ss = np.linspace(-0.6, 40, 1200)
    curve([pg(copy(s)) for s in ss], FAINT, 1.4, dash=[4, 3])
    n = 26
    for j in range(n):
        P = [pg(z) for z in shape(j)]
        a = 0.18 + 0.82 * (1 - j / n)
        col = PLUM if j else INK
        curve(P, col, 1.8 if j else 2.4, closed=True, fill=TINT[PLUM] if j else "#E3E3EE")
        point(*pg(copy(j)), col, 3.4)
    note("original", pg(Z0)[0], pg(Z0)[1] + 34, 11, INK, anchor="center", weight="bold")
    ring(*pg(F), ORANGE, 6)
    fx, fy = pg(F)
    sx.line(fx + 5, fy - 4, fx + 92, fy - 74, stroke=ORANGE, width=1.2)
    tex(r"$f = c + \frac{d}{1-a}$", fx + 96, fy - 76, 14, ORANGE)
    sx.arrow(pg(copy(0)), pg(copy(1)), col=GREEN, w=1.8, head=7)
    tex(r"$z\mapsto c+a(z-c)+d$", 548, top + 120, 15, INK, anchor="center")
    tex(r"$a=\lambda e^{i\theta}$", 548, top + 152, 15, INK, anchor="center")
    tex(rf"$\lambda={LAM},\ \theta={round(math.degrees(TH))}^\circ$", 548, top + 184, 12.5, DIM, anchor="center")
    note("one step (green); the dashed spiral through every copy", 345, H - 18, 11, anchor="center")

    top = panel(704, 0, 476, H, "b", "Why: conjugate by the fixed point", ORANGE)
    tex(r"$f = c+a(f-c)+d \;\Rightarrow\; f = c+\dfrac{d}{1-a}$", 942, top + 40, 15, INK, anchor="center")
    tex(r"$z\mapsto f+a(z-f)\quad\Rightarrow\quad z\mapsto f+a^{k}(z-f)$", 942, top + 84, 15, INK, anchor="center")
    note("copy k is one multiplication, not k steps:", 942, top + 116, 11, anchor="center")
    q = Plot(748, top + 140, 396, 150, (0, 6), (0, 1.05))
    q.axes(range(7), (0, 0.5, 1), r"$s$", r"$|a^s|$", grid=False)
    sv = np.linspace(0, 6, 400)
    q.curve(sv, LAM ** sv, ORANGE, 2.6)
    for j in range(7):
        q.point(j, LAM ** j, PLUM, 4.4)
    q.point(2.5, LAM ** 2.5, ORANGE, 5.4)
    note("s = 2.5: between copies", float(q.X(2.5)) + 10, float(q.Y(LAM ** 2.5)) - 10, 11, ORANGE, weight="bold")
    note("real s glides along the spiral: an animated offset moves copies smoothly,", 942, H - 40, 11,
         anchor="center")
    note("a fractional copy count fades the last one in;  a = 1: no fixed point, a plain move s·d", 942, H - 22, 11,
         anchor="center")
