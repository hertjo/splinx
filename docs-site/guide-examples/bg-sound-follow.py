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
# A whoosh and a card tied to the word "answers": the same line in two takes, each with what you hear (the voice,
# the whoosh) and what you see (frames of the card sliding in), on one time axis; then where the whoosh lands on
# the sample grid.
W, H = 1180, 740
FS, FPS = 48000, 30
LINE = "Then the model answers every question you ask"
WORDS = LINE.split(" ")
C = len(LINE)
STARTS = []
c = 0
for w in WORDS:
    STARTS.append(c)
    c += len(w) + 1
K = WORDS.index("answers")
DELTA = 0.12
TAKES = [(0.6, 3.2), (0.6, 4.4)]


def wt(ts, te, k):
    return ts + (te - ts) * STARTS[k] / C


def we(ts, te, k):
    return ts + (te - ts) * (STARTS[k] + len(WORDS[k])) / C


T = TimeRows(150, 1150, 0, 5)
t = np.linspace(0, 5, 3000)

with sx.doc("bg-sound-follow", W, H):
    for r, (ts, te) in enumerate(TAKES):
        y0 = 18 + r * 268
        sx.text("ab"[r], 18, y0 + 14, 16, INK, weight="bold")
        sx.text(f"{te - ts:.1f} s take", 40, y0 + 14, 12, DIM)
        a = wt(ts, te, K)
        # voice
        vy = y0 + 58
        T.label(vy, "voice")
        T.wave(vy, t, speech(t, [(wt(ts, te, k), we(ts, te, k)) for k in range(len(WORDS))]), h=15)
        for k, w in enumerate(WORDS):
            hot = k == K
            sx.text(w, float(T.x(wt(ts, te, k))), vy - 22, 10.5, ORANGE if hot else DIM, weight="bold" if hot else
                    "regular")
        # whoosh
        sy = y0 + 112
        T.label(sy, "sound")
        T.wave(sy, t, envelope(t, [(a + DELTA, "whoosh")]), h=14, col=ORANGE)
        # frames: a card sliding in over 0.6 s from since('answers')
        fy = y0 + 148
        T.label(fy + 30, "frames")
        times = [round(a - 0.4, 2), round(a + 0.3, 2), round(a + 1.0, 2)]

        def card(tt, x, y, w, h, a=a):
            u = min(max((tt - a) / 0.6, 0), 1)
            e = 3 * u * u - 2 * u ** 3
            cw, ch = w * 0.56, h * 0.42
            cx = x + w + 4 - (w + 4 - (w - cw) / 2) * e
            if e > 0:
                sx.rect(max(cx, x + 2), y + h * 0.29, min(cw, x + w - 2 - max(cx, x + 2)), ch, radius=4, fill=BLUE,
                        stroke=None, opacity=100 * min(1, e * 1.6))

        T.film(fy, times, 70, 56, card)
        T.marker(a, vy - 18, fy + 56, ORANGE, dash=[3, 3], w=1.2)
    # the shift between takes
    a1, a2 = wt(*TAKES[0], K), wt(*TAKES[1], K)
    sx.arrow((float(T.x(a1)), 250), (float(T.x(a2)) - 2, 294), col=ORANGE, w=1.4, head=6)
    T.axis(560, range(6))

    # ------------------------------------------------------------------ c: the sample grid
    tc = a2 + DELTA
    samp = round(tc * FS)
    sx.text("c", 18, 612, 16, INK, weight="bold")
    f0 = math.floor(tc * FPS)
    G = TimeRows(150, 1150, (f0 - 1) / FPS, (f0 + 1.6) / FPS)
    gy = 640
    for j in range(f0 - 1, f0 + 2):
        x = float(G.x(j / FPS))
        sx.line(x, gy, x, gy + 54, stroke=INK, width=1.6)
        sx.text(f"frame {j}", x + 5, gy + 10, 10.5, INK, weight="bold")
        sx.text(f"{j * FS // FPS:,}", x + 5, gy + 24, 10, DIM)
    for s_ in range((f0 - 1) * 1600, int((f0 + 1.6) * 1600) + 1, 100):
        x = float(G.x(s_ / FS))
        sx.line(x, gy + 40, x, gy + 48, stroke=FAINT, width=0.8)
    xc = float(G.x(samp / FS))
    sx.line(xc, gy + 2, xc, gy + 54, stroke=ORANGE, width=2.2)
    point(xc, gy + 44, ORANGE, 5)
    sx.text(f"{samp:,}", xc + 6, gy + 70, 11, ORANGE, weight="bold")
    G.label(gy + 44, "samples")
