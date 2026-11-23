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

# A card's fill (blue to gold) written as a colour expression on the word "wrap": the frames, the colour over time from the engine
# (OKLab), the same u blending sRGB numbers, and u itself.
from splinx.anim import keys, markers

W, H = 1180, 560
WORDS = [("it's", 0.35, 0.55), ("just", 0.62, 0.86), ("a", 0.92, 0.98), ("wrap", 1.05, 1.42), ("around", 1.5, 1.9),
         ("the", 1.95, 2.05), ("model", 2.1, 2.55)]
WRAP = 1.05
SRC = "mix('#3B5BDB', '#F59F00', easeExpoOut(since('wrap'), 0, 1.2, 0, 1))"
T = TimeRows(150, 1150, 0.3, 2.7)
t = np.linspace(0.3, 2.7, 3000)
ts = np.linspace(0.3, 2.7, 241)


def hexrgb(h):
    return np.array([int(h[i:i + 2], 16) for i in (1, 3, 5)], float)


def lin(c):
    c = c / 255.0
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


with sx.doc("bg-colour-expression", W, H):
    s = sx.session()
    # the expression on a probe card, sampled by the engine, then removed
    probe = sx.rect(-200, -200, 10, 10, fill="#3B5BDB", stroke=None)
    markers.set("wrap", WRAP)
    keys.expression(probe, "fill", SRC)
    oklab = [keys.value_at(probe, "fill", float(x)) for x in ts]
    keys.expression(probe, "opacity", "100 * easeExpoOut(since('wrap'), 0, 1.2, 0, 1)")
    u = np.array([keys.value_at(probe, "opacity", float(x)) / 100 for x in ts])
    s.ex("select.set", ids=[probe.id])
    s.ex("edit.clear")
    a, b = hexrgb("#3B5BDB"), hexrgb("#F59F00")
    srgb = [(a + (b - a) * v) for v in u]

    vy = 40
    T.label(vy, "voice")
    T.wave(vy, t, speech(t, [(w0, w1) for _, w0, w1 in WORDS]), h=13)
    for w, w0, _ in WORDS:
        col = ORANGE if w == "wrap" else DIM
        sx.text(w, float(T.x(w0)), vy - 20, 10.5, col, weight="bold" if w == "wrap" else "regular")

    fy = 86
    T.label(fy + 30, "frames")

    def frame(tt, x, y, w, h):
        c = oklab[int(round((tt - 0.3) / 0.01))]
        sx.rect(x + 10, y + 12, w - 20, h - 24, radius=6, fill=c, stroke=None)

    T.film(fy, [0.7, 1.1, 1.3, 1.5, 1.9, 2.4], 64, 60, frame)

    def band(y, cols, name):
        T.label(y + 9, name)
        step = (T.x1 - T.x0) / len(cols)
        for k, c in enumerate(cols):
            sx.rect(T.x0 + k * step, y, step + 0.6, 18, fill=c, stroke=None)

    band(196, oklab[:-1], "oklab")
    band(232, ["#%02x%02x%02x" % tuple(int(round(v)) for v in c) for c in srgb[:-1]], "srgb")

    # lightness of each band (the perceived lightness, OKLab L)
    def L(c):
        r, g, bb = lin(np.asarray(c, float))
        l_ = np.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * bb)
        m_ = np.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * bb)
        s_ = np.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * bb)
        return 0.2104542553 * l_ + 0.7936177850 * m_ - 0.0040720468 * s_

    ly = 290
    T.label(ly + 30, "lightness")
    Lo = [L(hexrgb(c)) for c in oklab]
    Ls = [L(c) for c in srgb]
    f = T.curve(ly, 70, ts, Lo, 0.5, 0.8, BLUE, 2.4)
    T.curve(ly, 70, ts, Ls, 0.5, 0.8, DIM, 2.0, dash=[5, 4])
    k = 105                                            # 1.35 s
    sx.text("oklab", float(T.x(ts[k])) - 14, f(Lo[k]) - 10, 10, BLUE, weight="bold", anchor="right")
    sx.text("srgb", float(T.x(ts[k])) + 6, f(Ls[k]) + 16, 10, DIM, weight="bold")

    uy = 396
    T.label(uy + 30, "u")
    T.curve(uy, 70, ts, u, 0, 1, ORANGE, 2.4)
    for v in (0, 1):
        sx.text(f"{v}", T.x0 - 8, uy + 70 - 70 * v + 4, 10, DIM, anchor="right")
    T.marker(WRAP, vy - 16, uy + 74, ORANGE, dash=[3, 3], w=1.1)
    T.axis(H - 44, [0.5, 1, 1.5, 2, 2.5])
