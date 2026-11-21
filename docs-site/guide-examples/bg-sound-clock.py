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
# Sound as the clock. (a) Blocks written by the audio thread, what is heard ℓ later, and the point each screen
# refresh reads. (b) A 90 ms stall: the sound runs on; frames drawn on the audio clock skip ahead to where the
# sound is, frames counted one per refresh fall behind for good. (c) Two quartz clocks drifting apart.
W, H = 1180, 820
FS, BLOCK, LAT, UI = 48000, 512, 0.020, 1 / 60

with sx.doc("bg-sound-clock", W, H):
    # --------------------------------------------------------------------------------------------- (a)
    sx.text("a", 18, 18, 16, INK, weight="bold")
    p = Plot(150, 56, 1000, 190, (0, 70), (0, 70))
    p.axes((0, 10, 20, 30, 40, 50, 60, 70), (0, 20, 40, 60), r"$\mathrm{ms}$", None, grid=False)
    sx.text("POSITION", 112, 150, 9.5, DIM, anchor="right", weight="bold", tracking=1.1)
    bms = BLOCK / FS * 1000
    k = 0
    while k * bms < 70:
        x0, x1 = float(p.X(k * bms)), float(p.X(min((k + 1) * bms, 70)))
        sx.rect(x0 + 1, 26, x1 - x0 - 2, 16, radius=3, fill=TINT[TEAL], stroke=TEAL, width=0.8)
        k += 1
    sx.text("BLOCKS", 136, 38, 9.5, TEAL, anchor="right", weight="bold", tracking=1.1)
    t = np.linspace(0, 70, 400)
    p.curve(t, t, FAINT, 1.4, dash=[4, 3])
    p.curve(t, np.clip(t - LAT * 1000, 0, None), BLUE, 2.6)
    for i in range(1, 5):
        now = i * UI * 1000
        est = max(now - LAT * 1000, 0)
        sx.line(p.X(now), p.y + p.h, p.X(now), p.Y(est), stroke=ORANGE, width=1, dash=[2, 2])
        p.point(now, est, ORANGE, 4.8)
    sx.text("written", float(p.X(66)), float(p.Y(66)) - 8, 10.5, DIM, anchor="right")
    sx.text("heard", float(p.X(66)), float(p.Y(46)) + 18, 10.5, BLUE, anchor="right", weight="bold")
    sx.line(p.X(64), p.Y(64), p.X(64), p.Y(44), stroke=INK, width=1.2)
    tex(r"$\ell$", float(p.X(64)) + 6, float(p.Y(54)) + 4, 12, INK)
    sx.text("refresh", float(p.X(1000 / 60)) + 6, float(p.Y(4)), 10, ORANGE, weight="bold")

    # --------------------------------------------------------------------------------------------- (b)
    sx.text("b", 18, 300, 16, INK, weight="bold")
    T = TimeRows(240, 1150, 0.25, 0.75, gutter=196)
    STALL = (0.40, 0.49)
    sx.rect(T.x(STALL[0]), 316, T.x(STALL[1]) - T.x(STALL[0]), 290, fill=TINT[RED], stroke=None)
    sx.text("stall", float(T.x(0.445)), 330, 10, RED, anchor="center", weight="bold")
    tt = np.linspace(0.25, 0.75, 2000)
    T.label(356, "sound")
    T.wave(356, tt, 0.55 + 0.25 * np.abs(np.sin(2 * np.pi * 6 * tt)) * (0.7 + 0.3 * np.sin(2 * np.pi * 90 * tt)),
           h=14)
    # refreshes at 60 Hz, none during the stall; every third one is drawn, for room
    allr = [0.25 + k * UI for k in range(int(round((STALL[0] - 0.25) / UI)) + 1)]
    allr += [STALL[1] + k * UI for k in range(int((0.75 - STALL[1]) / UI) + 1)]
    count = {rt: 0.25 + i * UI for i, rt in enumerate(allr)}        # a frame counter: one frame per refresh
    refresh = allr[::3]

    def ball(pos):
        def draw(_, x, y, w, h):
            sx.line(x + 4, y + h / 2, x + w - 4, y + h / 2, stroke=GRID, width=2, cap="round")
            point(x + 4 + (w - 8) * pos, y + h / 2, BLUE, 4.6)
        return draw

    for r, (name, col) in enumerate((("audio clock", BLUE), ("frame count", RED))):
        y = 394 + r * 100
        T.label(y + 22, name, col)
        drawn = 0
        for rt in refresh:
            shown = rt if r == 0 else count[rt]
            drawn += 1
            T.film(y, [rt], 44, 44, ball((shown - 0.25) / 0.5), label_times=False)
            if r == 1 and rt - shown > 0.01:
                sx.text(f"−{(rt - shown) * 1000:.0f} ms", float(T.x(rt)), y + 60, 9.5, RED, anchor="center",
                        weight="bold")
    T.axis(610, [0.3, 0.4, 0.5, 0.6, 0.7])

    # --------------------------------------------------------------------------------------------- (c)
    sx.text("c", 18, 660, 16, INK, weight="bold")
    r = Plot(150, 676, 930, 100, (0, 20), (0, 65))
    r.axes((0, 5, 10, 15, 20), (0, 45), r"$\mathrm{min}$", None, grid=False)
    sx.rect(r.x, r.Y(45), r.w, r.Y(0) - r.Y(45), fill=TINT[GREEN], stroke=None)
    sx.text("lip sync", r.x + 6, float(r.Y(45)) + 14, 10, GREEN, weight="bold")
    m = np.linspace(0, 20, 100)
    for ppm, col in ((25, PLUM), (50, ORANGE)):
        r.curve(m, m * 60 * ppm * 1e-3, col, 2.4)
        sx.text(f"{ppm} ppm", float(r.X(20)) + 6, float(r.Y(20 * 60 * ppm * 1e-3)) + 4, 10, col, weight="bold")
    sx.text("DRIFT (MS)", 112, 730, 9.5, DIM, anchor="right", weight="bold", tracking=1.1)
