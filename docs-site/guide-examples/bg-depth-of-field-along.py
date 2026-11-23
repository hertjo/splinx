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

from splinx.anim import frames, rig, space

# A bar 600 pt long lying in a 3D scene and receding from the viewer, rendered by the engine with the focus on its far
# end and then on its near end. Under the frames, the blur radius along the bar, aperture · |z − focus| / (2 · scene
# size), which changes continuously, with the levels the far-end-sharp frame is mixed from (dots), and the weights of
# those levels along the bar: hats over the Gaussian width σ = r / 2, adding up to 1. The levels are laid out as the
# renderer lays them out for the frame's pixels (about a pixel of σ apart, closer towards the sharp end, at most 8).
W, H = 1180, 600
LONG, WIDE, TALL, APERTURE = 600, 40, 40, 70
TILT, TURN = 86, 62
SCALE = 3
tmp = tempfile.mkdtemp()

with sx.doc("bar", 640, 220, out=tmp):
    bar = sx.extrude(sx.rect(20, 90, LONG, WIDE, radius=6, fill=BLUE, stroke=None), depth=TALL)
    ends = [sx.rect(x - 2, 90 + WIDE / 2 - 2, 4, 4, fill=None, stroke=None) for x in (22, 18 + LONG)]
    stage = space.scene([bar, *ends], tilt=TILT, turn=TURN)
    depth, at = [], []
    for e in ends:
        depth.append(float(space.focus(e, aperture=APERTURE)["focus"]))
        at.append(rig.bounds_at(e, 0.0)["center"])
    box = rig.bounds_at(bar, 0.0)
    for i, e in enumerate(ends):
        space.focus(e, aperture=APERTURE)
        frames.render_frames(os.path.join(tmp, f"f{i}"), format="ppm", fps=1, start=0, end=0, scale=SCALE)


def ppm(path):
    head = open(path, "rb").read().split(b"\n", 3)
    w, h = map(int, head[1].split())
    return np.frombuffer(head[3], np.uint8).reshape(h, w, 3)


# the frames cropped to the bar (with room for its blur), drawn on the figure's x scale
PAD = 26
cx0, cx1 = box["x"] - PAD, box["x"] + box["width"] + PAD
cy0, cy1 = box["y"] - PAD, box["y"] + box["height"] + PAD
X0, X1 = 260, 1100
k = (X1 - X0) / (cx1 - cx0)
fh = (cy1 - cy0) * k


def page_x(x):
    return X0 + (x - cx0) * k


S = math.sqrt(LONG ** 2 + WIDE ** 2 + TALL ** 2)   # the scene's size: its box's diagonal
xa, xb = at[0][0], at[1][0]
xs = np.linspace(xa, xb, 400)
d_of = lambda x: depth[0] + (depth[1] - depth[0]) * (x - xa) / (xb - xa)  # noqa: E731
radius = lambda d, f: APERTURE * abs(d - f) / (2 * S)  # noqa: E731


def levels(lo, hi):
    """The renderer's levels (Gaussian σ in pixels) for σ from lo to hi."""
    span = hi - lo
    if span <= 1e-3:
        return [lo]
    n = int(min(max(math.ceil(span) + 1, 2), 8))
    return [lo + span * (j / (n - 1)) ** 1.5 for j in range(n)]


def weight(lv, j, s):
    s = min(max(s, lv[0]), lv[-1])
    if j > 0 and s < lv[j]:
        return max(0.0, (s - lv[j - 1]) / (lv[j] - lv[j - 1]))
    if j + 1 < len(lv) and s > lv[j]:
        return max(0.0, (lv[j + 1] - s) / (lv[j + 1] - lv[j]))
    return 1.0


ph, wh = 130, 90
H = int(14 + 2 * (fh + 14) + 22 + ph + 30 + wh + 36)
with sx.doc("bg-depth-of-field-along", W, H):
    rows = [("far end sharp", depth[0], PLUM), ("near end sharp", depth[1], ORANGE)]
    y = 14
    for i, (name, f, col) in enumerate(rows):
        img = ppm(os.path.join(tmp, f"f{i}", "f-00001.ppm"))
        s = img.shape[0] / 220
        crop = img[int(cy0 * s):int(cy1 * s), int(cx0 * s):int(cx1 * s)]
        sx.rect(X0, y, X1 - X0, fh, radius=6, fill=WHITE, stroke=FAINT, width=0.9)
        sx.image(crop, X0 + 1, y + 1, X1 - X0 - 2, fh - 2, smooth=True)
        sx.text(name.upper(), X0 - 16, y + fh / 2 + 4, 9.5, col, anchor="right", weight="bold", tracking=1.1)
        y += fh + 14
    # the blur radius along the bar, on the frames' x: continuous, with the far-end-sharp frame's levels
    py = y + 22
    top = max(radius(depth[0], depth[1]), 1) * 1.12
    Y = lambda r: py + ph - r / top * ph  # noqa: E731
    sx.text("BLUR", X0 - 16, py + ph / 2 + 4, 9.5, DIM, anchor="right", weight="bold", tracking=1.1)
    sx.line(page_x(xa), py + ph, page_x(xb), py + ph, stroke=FAINT, width=1)
    rs = [radius(d_of(x), depth[0]) for x in xs]
    lv = levels(min(rs) / 2 * SCALE, max(rs) / 2 * SCALE)   # σ in the frame's pixels
    for name, f, col in rows:
        curve([(float(page_x(x)), Y(radius(d_of(x), f))) for x in xs], col, 2.4)
    # each level where the far-end-sharp radius reaches it
    r0, r1 = rs[0], rs[-1]
    level_x = [xa + (xb - xa) * (2 * s / SCALE - r0) / (r1 - r0) for s in lv]
    for x, s in zip(level_x, lv):
        point(float(page_x(x)), Y(2 * s / SCALE), PLUM, 3.6)
    sx.text("r", page_x(xb) + 8, Y(r1) + 4, 11, PLUM, weight="bold")
    # the levels' weights along the bar (far end sharp): hats adding up to 1
    wy = py + ph + 30
    WY = lambda v: wy + wh - v * wh  # noqa: E731
    sx.text("WEIGHTS", X0 - 16, wy + wh / 2 + 4, 9.5, DIM, anchor="right", weight="bold", tracking=1.1)
    sx.line(page_x(xa), wy + wh, page_x(xb), wy + wh, stroke=FAINT, width=1)
    sx.line(page_x(xa), WY(1), page_x(xb), WY(1), stroke=FAINT, width=1, dash=[5, 4])
    sx.text("1", page_x(xa) - 8, WY(1) + 4, 10, DIM, anchor="right")
    sx.text("0", page_x(xa) - 8, WY(0) + 4, 10, DIM, anchor="right")
    sig = [r / 2 * SCALE for r in rs]
    tints = [PLUM, TEAL]
    for j in range(len(lv)):
        # each hat only where it is above 0 (with the points where it meets 0)
        w = [weight(lv, j, s) for s in sig]
        on = [i for i in range(len(xs)) if w[i] > 0 or (i > 0 and w[i - 1] > 0) or (i + 1 < len(xs) and w[i + 1] > 0)]
        curve([(float(page_x(xs[i])), WY(w[i])) for i in on], tints[j % 2], 2.0)
    for x, t in ((xa, "far end"), (xb, "near end")):
        sx.line(page_x(x), wy + wh, page_x(x), wy + wh + 5, stroke=FAINT, width=1)
        sx.text(t, float(page_x(x)), wy + wh + 19, 10, DIM, anchor="center")
