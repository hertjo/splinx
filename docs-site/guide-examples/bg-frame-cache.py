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
import os
import tempfile

from splinx.anim import frames, keys

# A heavy scene (72 blurred, glowing dots, turned and scaled as one group) at 30 fps. Each frame is rendered by the
# engine on its own at 3 pixels per point (a large canvas on a sharp screen) and timed; one screen refresh at 30 fps is 33.3 ms. Drawn live, a frame that takes longer holds
# the screen for as many refreshes as it needs, so frames are skipped; from the cache every frame shows on time.
W, H = 1180, 390
FPS, DUR = 30, 3.0
T = TimeRows(250, 1080, 0, DUR, gutter=150)
FT = [0.3, 1.0, 1.7, 2.4]
COLS = [BLUE, ORANGE, GREEN, PLUM, TEAL]
tmp = tempfile.mkdtemp()
times = []
with sx.doc("cache-scene", 480, 270, out=tmp):
    s = sx.session()
    ids = []
    for i in range(72):
        x, y = 24 + (i % 12) * 37, 30 + (i // 12) * 36
        d = s.ex("shape.ellipse", x=x, y=y, width=26, height=26,
                 appearance={"fill": COLS[i % 5], "stroke": None, "width": 1.0})["id"]
        s.ex("effect.apply", ids=[d], effect="blur.gaussian", params={"radius": 9})
        s.ex("effect.apply", ids=[d], effect="stylize.outerGlow", params={"blur": 22})
        ids.append(d)
    g = s.ex("object.group", ids=ids)["id"]
    keys.key(g, "rotation", 0, 0, ease="smooth")
    keys.key(g, "rotation", DUR, 30)
    keys.key(g, "scale", 0, 0.6, ease="smooth")
    keys.key(g, "scale", DUR / 2, 1.0, ease="smooth")
    keys.key(g, "scale", DUR, 0.6)
    keys.settings(duration=DUR, fps=FPS)
    for k in range(int(DUR * FPS)):
        r = frames.render_frames(os.path.join(tmp, f"k{k}"), format="ppm", fps=FPS, start=k / FPS, end=k / FPS, scale=3)
        times.append(1000 * r["seconds"])
    for i, t in enumerate(FT):
        frames.render_frames(os.path.join(tmp, f"f{i}"), format="ppm", fps=1, start=t, end=t, scale=1)
times = np.array(times)
REFRESH = 1000 / FPS


def ppm(path):
    head = open(path, "rb").read().split(b"\n", 3)
    w, h = map(int, head[1].split())
    return np.frombuffer(head[3], np.uint8).reshape(h, w, 3)


# drawn live: the screen shows a frame, then the newest playhead time once it is drawn
shown_live, clock = [], 0.0
while clock < DUR * 1000:
    k = min(int(clock / REFRESH), len(times) - 1)
    shown_live.append(k)
    clock += np.ceil(times[k] / REFRESH) * REFRESH

with sx.doc("bg-frame-cache", W, H):
    fw, fh = 150, 84
    T.label(12 + fh / 2, "frames")

    def draw(t, x, y, w, h):
        sx.image(ppm(os.path.join(tmp, f"f{FT.index(t)}", "f-00001.ppm")), x + 1, y + 1, w - 2, h - 2, smooth=True)

    T.film(12, FT, fw, fh, draw)
    # draw time per frame, against one refresh
    y0, h0 = 130, 100
    T.label(y0 + h0 / 2, "draw")
    top = max(float(times.max()) * 1.1, REFRESH * 1.6)
    Y = lambda v: y0 + h0 - v / top * h0
    bw = (T.x1 - T.x0) / len(times) * 0.7
    for k, ms in enumerate(times):
        x = float(T.x((k + 0.5) / FPS))
        sx.rect(x - bw / 2, Y(ms), bw, y0 + h0 - Y(ms), fill=BLUE if ms > REFRESH else TINT[BLUE], stroke=None)
    sx.line(T.x0, Y(REFRESH), T.x1, Y(REFRESH), stroke=ORANGE, width=1.2, dash=[5, 4])
    sx.text("33 ms", T.x0 - 8, Y(REFRESH) + 4, 9.5, ORANGE, anchor="right")
    sx.line(T.x0, y0 + h0, T.x1, y0 + h0, stroke=FAINT, width=1)
    # which frames reach the screen
    for name, y, ks, col in (("live", 258, shown_live, ORANGE), ("cached", 292, list(range(len(times))), GREEN)):
        T.label(y + 6, name)
        for k in ks:
            x = float(T.x((k + 0.5) / FPS))
            sx.line(x, y, x, y + 12, stroke=col, width=2)
    T.axis(H - 32, [0, 0.5, 1, 1.5, 2, 2.5, 3])
