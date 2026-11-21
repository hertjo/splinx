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
_axes0 = Plot.axes
Plot.axes = lambda self, *a, **k: _axes0(self, *a, **{**k, "grid": False})
# Playing faster or slower with the pitch kept (WSOLA), scrubbing, and the fades and soft clip that keep it clean:
# (a) windows read from the input every H·v frames, each nudged to line up with the last, laid down every H frames;
# (b) the result against plain resampling; (c) a scrub snippet and the 4 ms fades; (d) the soft clip.
W, H = 1180, 864
FS = 8000                      # a low rate keeps the drawing light; the method is the same
N = int(0.021 * FS) // 2 * 2   # ~21 ms windows
HOP = N // 2
SEARCH = int(0.005 * FS)
V = 1.5
rng = np.random.default_rng(4)


def tone(n, f=220.0):
    t = np.arange(n) / FS
    return (np.sin(2 * np.pi * f * t) + 0.45 * np.sin(2 * np.pi * 2 * f * t + 0.7)) * (0.6 + 0.4 * np.sin(2 * np.pi * 3 * t))


x = tone(int(0.30 * FS))
win = np.hanning(N + 1)[:-1]


def wsola(x, v):
    out = np.zeros(int(len(x) / v) + N)
    reads, shifts = [], []
    prev = None
    k = 0
    while True:
        nominal = int(k * HOP * v)
        if nominal + N + SEARCH >= len(x):
            break
        best = nominal
        if prev is not None:
            ref = x[prev + HOP: prev + HOP + N]          # the natural continuation of the last window
            bestc = -2
            for d in range(-SEARCH, SEARCH + 1):
                a = nominal + d
                if a < 0:
                    continue
                seg = x[a:a + N]
                c = float(np.dot(seg, ref) / (np.linalg.norm(seg) * np.linalg.norm(ref) + 1e-9))
                if c > bestc:
                    bestc, best = c, a
        out[k * HOP: k * HOP + N] += x[best:best + N] * win
        reads.append(best)
        shifts.append(best - nominal)
        prev = best
        k += 1
    return out[:k * HOP], reads, shifts


y, reads, shifts = wsola(x, V)

with sx.doc("bg-sound-speed", W, H):
    # ------------------------------------------------------------------------------- (a) how WSOLA builds it
    top = panel(0, 0, W, 290, "a", f"WSOLA at {V}×: read every H·v, lay down every H, nudge to match", TEAL)
    px = Plot(70, top + 24, 1060, 80, (0, len(x) / FS * 1000), (-1.6, 1.6))
    curve(px.P(np.arange(len(x)) / FS * 1000, x), "#9AA7C7", 1.0)
    note("input", 62, top + 68, 11, DIM, anchor="right", weight="bold")
    cols = [TEAL, ORANGE]
    for k, a in enumerate(reads[:14]):
        x0, x1 = float(px.X(a / FS * 1000)), float(px.X((a + N) / FS * 1000))
        yb = top + 108 + (k % 2) * 12
        sx.rect(x0, yb, x1 - x0, 8, radius=4, fill=TINT[cols[k % 2]], stroke=cols[k % 2], width=0.9)
    py_ = Plot(70, top + 170, 1060, 80, (0, len(x) / FS * 1000), (-1.6, 1.6))
    for k in range(min(14, len(reads))):
        x0, x1 = float(py_.X(k * HOP / FS * 1000)), float(py_.X((k * HOP + N) / FS * 1000))
        yb = top + 146 + (k % 2) * 12
        sx.rect(x0, yb, x1 - x0, 8, radius=4, fill=TINT[cols[k % 2]], stroke=cols[k % 2], width=0.9)
        a = reads[k]
        xa = float(px.X((a + N / 2) / FS * 1000))
        xb = float(py_.X((k * HOP + N / 2) / FS * 1000))
        sx.line(xa, top + 120 + (k % 2) * 12, xb, top + 146 + (k % 2) * 12, stroke=FAINT, width=0.8)
    curve(py_.P(np.arange(len(y)) / FS * 1000, y), TEAL, 1.3)
    note("output", 62, top + 214, 11, TEAL, anchor="right", weight="bold")

    # ---------------------------------------------------------------------------- (b) pitch kept vs resampled
    top = panel(0, 304, 580, 320, "b", "Faster: resample vs WSOLA", TEAL)
    seg = 0.03
    n = int(seg * FS)
    rows = [("1×", x[:n], INK), ("1.5×, resampled: pitch up a fifth", x[:int(n * V)][::1][np.round(np.arange(n) * V).astype(int)], RED),
            ("1.5×, WSOLA: same pitch", y[HOP:HOP + n], TEAL)]
    for r, (name, sig, col) in enumerate(rows):
        pr = Plot(40, top + 22 + r * 74, 510, 40, (0, seg * 1000), (-1.6, 1.6))
        curve(pr.P(np.arange(len(sig)) / FS * 1000, sig), col, 1.6)
        note(name, 40, top + 18 + r * 74, 11, col, weight="bold")

    # -------------------------------------------------------------------------- (c) scrub snippet and fades
    top = panel(594, 304, W - 594, 320, "c", "Scrubbing: an 80 ms snippet, faded", ORANGE)
    sn = np.arange(int(0.08 * FS)) / FS
    fade = np.minimum(1, np.minimum(sn / 0.004, (0.08 - sn) / 0.004))
    sig = tone(len(sn), 330) * fade
    pc = Plot(640, top + 30, 500, 120, (0, 80), (-1.6, 1.6))
    pc.axes((0, 4, 40, 76, 80), (), r"$\mathrm{ms}$", None, grid=False)
    curve(pc.P(sn * 1000, 1.45 * fade), ORANGE, 1.6, dash=[4, 3])
    curve(pc.P(sn * 1000, sig), BLUE, 1.2)

    # -------------------------------------------------------------------------------------- (d) the soft clip
    top = panel(0, 638, W, H - 638, "d", "The soft clip: full scale is never crossed", PLUM)
    pd = Plot(70, top + 20, 1040, 130, (0, 1.6), (0, 1.05))
    pd.axes((0, 0.891, 1.4), (0, 1), r"$|x|$", r"$|y|$", grid=True, xfmt="{:g}", yfmt="{:g}")
    a = np.linspace(0, 1.6, 400)
    k_ = 0.891
    yy = np.where(a <= k_, a, k_ + (1 - k_) * np.tanh((a - k_) / (1 - k_)))
    pd.curve(a, np.minimum(a, 1.05), FAINT, 1.4, dash=[4, 3])
    pd.curve(a, yy, PLUM, 2.6)
