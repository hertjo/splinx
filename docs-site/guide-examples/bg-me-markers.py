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
# Words on the timeline: each word of a narration line gets a marker at its share of the line's characters; when
# the line is re-voiced (longer), the markers move and a motion written against a word, since('answers'), moves too.
W, H = 1180, 390
LINE = "Then the model answers every question you ask."
words = []
c = 0
for w in LINE.split(" "):
    words.append((w, c))
    c += len(w) + 1
C = len(LINE)

with sx.doc("bg-me-markers", W, H):
    top = panel(0, 0, W, H, "a", "Markers by character share, and a motion tied to one", TEAL)
    for row, (Ts, Te, name) in enumerate(((0.6, 3.2, "take 1"), (0.6, 4.4, "take 2, said slower"))):
        y = top + 50 + row * 150
        p = Plot(120, y, 980, 10, (0, 5), (0, 1))
        sx.line(p.X(0), y, p.X(5), y, stroke=FAINT, width=2, cap="round")
        sx.rect(p.X(Ts), y - 9, p.X(Te) - p.X(Ts), 18, radius=9, fill=TINT[TEAL], stroke=TEAL, width=1)
        note(name, 104, y + 4, 11.5, TEAL, anchor="right", weight="bold")
        for k, (w, cc) in enumerate(words):
            tw = Ts + (Te - Ts) * cc / C
            x = float(p.X(tw))
            sx.line(x, y - 13, x, y + 13, stroke=INK if w != "answers" else ORANGE, width=1.4)
            note(w, x + 2, y - 18 - (k % 2) * 13, 10, INK if w != "answers" else ORANGE, anchor="left",
                 weight="bold" if w == "answers" else "regular")
            if w == "answers":
                # the motion keyed by since('answers'): a card slides in over 0.6 s from that marker
                xs = np.linspace(0, 0.6, 40)
                prog = 3 * (xs / 0.6) ** 2 - 2 * (xs / 0.6) ** 3
                pts = [(float(p.X(tw + a)), y + 66 - 34 * b) for a, b in zip(xs, prog)]
                curve(pts, ORANGE, 2.4)
                curve([(float(p.X(tw + 0.6)), y + 32), (float(p.X(5)), y + 32)], ORANGE, 2.4)
                sx.line(x, y + 13, x, y + 66, stroke=ORANGE, width=1, dash=[3, 3])
                note("card in: since('answers')", float(p.X(tw + 0.66)), y + 52, 10.5, ORANGE, weight="bold")
        for tv in range(6):
            note(f"{tv} s", float(p.X(tv)), y + 88, 9.5, DIM, anchor="center")
    tex(r"$T_s + (T_e - T_s)\,\frac{c}{C}$", W / 2, H - 40, 15, INK, anchor="center")
    note("c: characters before the word, C: in the line.  Re-run fromNarration after a re-voice: markers and every "
         "motion keyed to a word move with the voice", W / 2, H - 16, 10.5, DIM, anchor="center")
