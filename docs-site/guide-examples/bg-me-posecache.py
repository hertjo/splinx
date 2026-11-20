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
# Copy on write and the pose cache: the rest pose, frame t (the moving dot copied with its ancestors), and the next
# frame (the dot stopped: the cache hands back last frame's pointer; the label fades: copied). Below, which frames
# of a short animation are drawn and which come back unchanged.
W, H = 1180, 490
TREE = {"document": None, "layer A": "document", "layer B": "document", "card group": "layer A",
        "card": "card group", "title": "card group", "dot": "card group", "label": "layer B", "arrow": "layer B"}
POS = {"document": (0.5, 0), "layer A": (0.28, 1), "layer B": (0.76, 1), "card group": (0.28, 2),
       "card": (0.08, 3), "title": (0.28, 3), "dot": (0.48, 3), "label": (0.68, 3), "arrow": (0.88, 3)}
REST, COPY, CACHE = (FAINT, "#ECEDF3", DIM), (BLUE, TINT[BLUE], BLUE), (GREEN, TINT[GREEN], GREEN)


def tree(x0, w, title, kinds, sub):
    y0 = 70
    note(title, x0 + w / 2, 30, 13, INK, anchor="center", weight="bold")
    note(sub, x0 + w / 2, 48, 10.5, DIM, anchor="center")
    xy = {k: (x0 + 20 + p[0] * (w - 40), y0 + 20 + p[1] * 62) for k, p in POS.items()}
    for k, par in TREE.items():
        if par:
            (a, b), (c, d) = xy[par], xy[k]
            sx.line(a, b + 13, c, d - 13, stroke=FAINT, width=1.2)
    for k, (x, y) in xy.items():
        stroke, fill, txt = kinds.get(k, REST)
        bw = sx.textw(k, 10.5) + 16
        sx.rect(x - bw / 2, y - 13, bw, 26, radius=13, fill=fill, stroke=stroke, width=1.4)
        note(k, x, y + 4, 10.5, txt if txt != DIM else INK, anchor="center", weight="bold" if k in kinds else "regular")
    return xy


with sx.doc("bg-me-posecache", W, H):
    pw = (W - 2 * 14) / 3
    for i in range(3):
        sx.rect(i * (pw + 14), 0, pw, 340, radius=12, fill=PANEL, stroke=None)
    tree(0, pw, "Rest pose", {}, "the document as drawn")
    path = {"document": COPY, "layer A": COPY, "card group": COPY, "dot": COPY}
    tree(pw + 14, pw, "Frame t", path, "the dot moves: Arc::make_mut copies it and its ancestors")
    nxt = {"document": COPY, "layer B": COPY, "label": COPY, "layer A": CACHE, "card group": CACHE, "dot": CACHE}
    tree(2 * (pw + 14), pw, "Frame t + 1/fps", nxt, "dot stopped: last frame's pointer; label fades: copied")
    lx = 30
    for (stroke, fill, _), name in ((REST, "same pointer as the rest pose"), (COPY, "copied this frame"),
                                    (CACHE, "equal to last frame: its pointer, from the PoseCache")):
        sx.rect(lx, 312, 26, 14, radius=7, fill=fill, stroke=stroke, width=1.4)
        note(name, lx + 32, 323, 10.5, INK)
        lx += 40 + sx.textw(name, 10.5) + 24

    sx.rect(0, 354, W, H - 354, radius=12, fill=PANEL, stroke=None)
    note("A 4 s animation at 6 fps, as export sees it", 22, 380, 12.5, INK, weight="bold")
    moving = [1 if (2 <= k <= 7 or 14 <= k <= 17) else 0 for k in range(24)]
    fw = (W - 60) / 24
    for k, m in enumerate(moving):
        x = 30 + k * fw
        first = k == 0 or moving[k - 1] != m or m
        drawn = m or k == 0 or (moving[k - 1] == 1 and m == 0)
        col = BLUE if drawn else GREEN
        sx.rect(x + 2, 398, fw - 4, 40, radius=5, fill=TINT[col], stroke=col, width=1.2 if drawn else 0.8)
        if drawn:
            sx.circle(x + fw / 2, 418, 5, fill=col, stroke=None)
        else:
            note("=", x + fw / 2, 423, 13, GREEN, anchor="center", weight="bold")
        note(str(k), x + fw / 2, 454, 9.5, DIM, anchor="center")
    note("● drawn (something changed)    = the previous frame again (Posed::unchanged): written, not drawn",
         W / 2, H - 14, 11, DIM, anchor="center")
