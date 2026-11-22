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
import time

from splinx.anim import frames, keys

# The render queue on two documents, a wide 16:9 page and a tall 9:16 one, each a card sliding in over 1.5 s.
# A preset with a box renders exactly that box: the artboard fitted inside, keeping its aspect, the rest padded
# (shaded here; white in the file). The GIF preset gives only a width: the artboard is scaled to it.
# Right: the queue of the wide page rendered item by item, timed when this page was built.
W, H = 1180, 400
PRESETS = ["1080p", "vertical", "square", "gif"]
BOX = {p["name"]: (p["width"], p["height"]) for p in []}
tmp = tempfile.mkdtemp()
PX = 0.05          # page points per output pixel in the thumbnails
times = {}


def page(name, w, h, queue):
    with sx.doc(name, w, h, out=tmp):
        card = sx.rect(w * 0.12, h * 0.35, w * 0.76, h * 0.3, radius=10, fill=BLUE, stroke=None)
        keys.key(card, "x", 0, -w * 0.4, ease="smooth")
        keys.key(card, "x", 1.5, 0)
        keys.key(card, "opacity", 0, 0, ease="smooth")
        keys.key(card, "opacity", 0.8, 100)
        keys.settings(duration=1.5, fps=30)
        frames.render_frames(os.path.join(tmp, name), format="ppm", fps=1, start=1.5, end=1.5, scale=1)
        boxes = {p["name"]: (p["width"], p["height"]) for p in frames.render_presets()}
        if queue:
            for p in PRESETS:
                frames.queue_add(p, os.path.join(tmp, f"{name}-{p}"))
                t0 = time.perf_counter()
                frames.queue_run()
                times[p] = time.perf_counter() - t0
            frames.queue_remove(all=True)
        return boxes


boxes = page("wide", 480, 270, True)
page("tall", 270, 480, False)


def ppm(path):
    head = open(path, "rb").read().split(b"\n", 3)
    w, h = map(int, head[1].split())
    return np.frombuffer(head[3], np.uint8).reshape(h, w, 3)


def fit(box, w, h):
    bw, bh = box
    s = min(bw / w if bw else 1e9, bh / h if bh else 1e9)
    return w * s, h * s


T = TimeRows(640, 1150, 0, max(sum(times.values()) * 1.08, 1.0), gutter=150)
with sx.doc("bg-render-queue", W, H):
    pic = {n: ppm(os.path.join(tmp, n, "f-00001.ppm")) for n in ("wide", "tall")}
    cols = {"wide": 250, "tall": 450}
    sx.text("WIDE", cols["wide"], 18, 9.5, DIM, anchor="center", weight="bold", tracking=1.1)
    sx.text("TALL", cols["tall"], 18, 9.5, DIM, anchor="center", weight="bold", tracking=1.1)
    sx.text("QUEUE", T.x0, 18, 9.5, DIM, weight="bold", tracking=1.1)
    y, t0 = 34, 0.0
    for p in PRESETS:
        bw, bh = boxes[p]
        bh = bh or round(bw * 270 / 480)
        tall = 640 * 480 / 270 if not boxes[p][1] else bh
        rowh = max(tall * PX, 1920 * PX * 0.5) + 14
        T.label(y + rowh / 2 - 4, p)
        for n, (w, h) in (("wide", (480, 270)), ("tall", (270, 480))):
            cx, cy = cols[n], y + rowh / 2 - 4
            box = (bw, boxes[p][1] or None)
            fw, fh = fit((bw, boxes[p][1] or 0), w, h)
            if boxes[p][1]:
                # the output is exactly the box: the artboard fitted inside, the rest padded (shaded here)
                sx.rect(cx - bw * PX / 2, cy - bh * PX / 2, bw * PX, bh * PX, fill="#ECEEF4", stroke=DIM, width=0.8)
                ow, oh = bw, bh
            else:
                ow, oh = fw, fh
            sx.image(pic[n], cx - fw * PX / 2, cy - fh * PX / 2, fw * PX, fh * PX, smooth=True)
            if not boxes[p][1]:
                sx.rect(cx - fw * PX / 2, cy - fh * PX / 2, fw * PX, fh * PX, fill=None, stroke=DIM, width=0.8)
            sx.text(f"{round(ow)} × {round(oh)}", cx + max(bw, fw) * PX / 2 + 8, cy + 4, 9.5, DIM)
        d = times[p]
        x0, x1 = float(T.x(t0)), float(T.x(t0 + d))
        sx.rect(x0, y + rowh / 2 - 12, max(x1 - x0, 2), 16, radius=3, fill=TINT[GREEN], stroke=GREEN, width=1)
        sx.text(f"{d:.2f} s", x1 + 6, y + rowh / 2, 9.5, DIM)
        t0 += d
        y += rowh
    T.axis(H - 30, [round(k * 0.5, 1) for k in range(int(T.t1 / 0.5) + 1)])
