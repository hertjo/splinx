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


# ---------------------------------------------------------------- v2: rows on one time axis (frames · sound · numbers)
class TimeRows:
    """A figure made of rows that share one time axis: x(t) maps seconds to the page."""

    def __init__(self, x0, x1, t0, t1, gutter=None):
        self.x0, self.x1, self.t0, self.t1 = x0, x1, t0, t1
        self.gutter = gutter if gutter is not None else x0 - 14

    def x(self, t):
        return self.x0 + (np.asarray(t, float) - self.t0) / (self.t1 - self.t0) * (self.x1 - self.x0)

    def label(self, y, text, col=DIM):
        sx.text(text.upper(), self.gutter, y + 4, 9.5, col, anchor="right", weight="bold", tracking=1.1)

    def axis(self, y, ticks, fmt="{:g} s"):
        sx.line(self.x0, y, self.x1, y, stroke=FAINT, width=1)
        for t in ticks:
            sx.line(self.x(t), y, self.x(t), y + 4, stroke=FAINT, width=1)
            sx.text(fmt.format(t), float(self.x(t)), y + 17, 10, DIM, anchor="center")

    def marker(self, t, y0, y1, col=ORANGE, text=None, dash=None, w=1.4):
        x = float(self.x(t))
        sx.line(x, y0, x, y1, stroke=col, width=w, dash=dash)
        if text:
            sx.text(text, x + 4, y0 + 2, 10, col, weight="bold")

    def wave(self, y, t, s, h=16, col="#8E99BA"):
        """A waveform as a filled envelope, centred on y, ±h."""
        X = self.x(t)
        top = [(float(a), y - h * float(v)) for a, v in zip(X, s)]
        bot = [(float(a), y + h * float(v)) for a, v in zip(X[::-1], s[::-1])]
        sx.poly(top + bot, closed=True, fill=col, stroke=None)

    def curve(self, y, h, t, v, lo, hi, col=BLUE, w=2.4, dash=None):
        Y = y + h - (np.asarray(v, float) - lo) / (hi - lo) * h
        curve(list(zip(self.x(t), Y)), col, w, dash)
        return lambda vv: y + h - (vv - lo) / (hi - lo) * h

    def film(self, y, times, fw, fh, draw, label_times=True, fill=WHITE):
        """A strip of small frames centred on their times; draw(t, x, y, w, h) fills each."""
        for t in times:
            cx = float(self.x(t))
            sx.rect(cx - fw / 2, y, fw, fh, radius=5, fill=fill, stroke=FAINT, width=0.9)
            draw(t, cx - fw / 2, y, fw, fh)
            if label_times:
                sx.text(f"{t:g}", cx, y + fh + 13, 9.5, DIM, anchor="center")


def envelope(t, events, rng_seed=1):
    """A sound's amplitude envelope (0..1) from events [(start, kind)]: whoosh, impact, chime, tick."""
    env = np.zeros_like(t)
    for st, kind in events:
        u = t - st
        if kind == "whoosh":
            m = (u >= 0) & (u <= 0.6)
            env[m] = np.maximum(env[m], np.sin(np.pi * u[m] / 0.6) ** 1.5 * 0.85)
        elif kind == "impact":
            m = u >= 0
            env[m] = np.maximum(env[m], np.exp(-u[m] / 0.12))
        elif kind == "chime":
            m = u >= 0
            env[m] = np.maximum(env[m], 0.7 * np.exp(-u[m] / 0.6))
        elif kind == "tick":
            m = (u >= 0) & (u < 0.05)
            env[m] = np.maximum(env[m], 0.9 * np.exp(-u[m] / 0.012))
    rng = np.random.default_rng(rng_seed)
    return env * (0.75 + 0.25 * rng.random(len(t)))


def speech(t, words, rng_seed=3):
    """A speech envelope: one bump per (start, end) word."""
    env = np.zeros_like(t)
    rng = np.random.default_rng(rng_seed)
    for a, b in words:
        m = (t >= a) & (t <= b)
        u = (t[m] - a) / max(b - a, 1e-6)
        env[m] = np.sin(np.pi * u) ** 0.6 * (0.55 + 0.4 * rng.random())
    return env * (0.7 + 0.3 * rng.random(len(t)))
# (a) Zooming the Timeline about the pointer: the same keys at 1×, 3× and 9×; the time under the pointer stays put.
# (b) Snapping in screen points: a key dragged to 2.24 s snaps to the marker at 2.30 s when zoomed out, but zoomed in
# 8× nothing is within reach and it lands on the nearest frame.
W, H = 1180, 560
KEYS = [0.9, 2.4, 3.9, 5.5, 5.95, 6.45, 7.0, 8.6]
P = 6.2
X0, X1 = 150, 1150


def ruler(y, t0, t1, keys, label, col=INK, marks=()):
    T = TimeRows(X0, X1, t0, t1)
    sx.rect(X0, y, X1 - X0, 30, radius=6, fill=PANEL, stroke=None)
    step = [s for s in (0.1, 0.2, 0.5, 1, 2) if (t1 - t0) / s <= 12][0]
    k = math.ceil(t0 / step)
    while k * step <= t1:
        tv = k * step
        sx.line(T.x(tv), y + 22, T.x(tv), y + 30, stroke=FAINT, width=1)
        sx.text(f"{tv:g}", float(T.x(tv)) + 3, y + 14, 9.5, DIM)
        k += 1
    for kt in keys:
        if t0 <= kt <= t1:
            x = float(T.x(kt))
            sx.poly([(x, y + 34), (x + 6, y + 40), (x, y + 46), (x - 6, y + 40)], closed=True, fill=BLUE, stroke=None)
    T.label(y + 20, label, col)
    return T


with sx.doc("bg-timeline-zoom", W, H):
    sx.text("a", 18, 18, 16, INK, weight="bold")
    spans = [(0, 10, "1×"), (P - (P - 0) / 3, P + (10 - P) / 3, "3×"), (P - P / 9, P + (10 - P) / 9, "9×")]
    Ts = []
    for r, (t0, t1, name) in enumerate(spans):
        Ts.append(ruler(28 + r * 72, t0, t1, KEYS, name))
    x = float(Ts[0].x(P))
    sx.line(x, 20, x, 28 + 2 * 72 + 50, stroke=ORANGE, width=1.6)
    sx.text("pointer", x + 5, 22, 10, ORANGE, weight="bold")
    for r in range(2):
        for kt in KEYS:
            a, b = Ts[r], Ts[r + 1]
            if b.t0 <= kt <= b.t1:
                sx.line(a.x(kt), 28 + r * 72 + 48, b.x(kt), 28 + (r + 1) * 72 - 2, stroke=FAINT, width=0.8,
                        dash=[2, 3])

    # ----------------------------------------------------------------------------------------------- (b)
    sx.text("b", 18, 288, 16, INK, weight="bold")
    TGT = [(2.0, "key", BLUE), (2.15, "key", BLUE), (2.3, "marker", ORANGE), (2.6, "playhead", INK)]
    DRAG = 2.24
    for r, (zoom, name) in enumerate(((1, "1×"), (8, "8×"))):
        y = 318 + r * 112
        T = TimeRows(X0, X1, 1.8, 2.8)
        reach = 7 / ((X1 - X0) * zoom / 10)          # 7 pt in seconds at this zoom (10 s across at 1×)
        sx.line(X0, y + 26, X1, y + 26, stroke=FAINT, width=1)
        for tv, kind, col in TGT:
            x = float(T.x(tv))
            sx.rect(float(T.x(tv - reach)), y + 6, float(T.x(tv + reach)) - float(T.x(tv - reach)), 40, radius=4,
                    fill=TINT[col if col != INK else BLUE], stroke=None)
            if kind == "key":
                sx.poly([(x, y + 19), (x + 7, y + 26), (x, y + 33), (x - 7, y + 26)], closed=True, fill=BLUE,
                        stroke=None)
            else:
                sx.line(x, y + 8, x, y + 44, stroke=col, width=2.2)
        land = min((tv for tv, _, _ in TGT if abs(tv - DRAG) <= reach), key=lambda v: abs(v - DRAG), default=None)
        got = land if land is not None else round(DRAG * 30) / 30
        xd, xg = float(T.x(DRAG)), float(T.x(got))
        sx.line(xd, y, xd, y + 52, stroke=DIM, width=1.2, dash=[3, 3])
        sx.arrow((xd, y + 62), (xg, y + 62), col=INK, w=1.4, head=6) if abs(xg - xd) > 6 else point(xg, y + 62, INK, 4)
        sx.text(f"{got:.3f} s", xg + 8, y + 66, 10.5, INK, weight="bold")
        T.label(y + 26, name)
    sx.text("dragged to 2.24 s", float(TimeRows(X0, X1, 1.8, 2.8).x(DRAG)) - 6, 312, 10, DIM, anchor="right")
    T.axis(H - 26, [1.8, 2.0, 2.2, 2.4, 2.6, 2.8])
