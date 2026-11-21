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
# The mix and its loudness: (a) equal-power vs linear crossfades; (b) the music ducking under the voice; (c) the
# K-weighting filter; (d) gated integrated loudness; (e) true peak between the samples; (f) the look-ahead limiter.
W, H = 1180, 800
FS = 48000

# BS.1770 K-weighting at 48 kHz: a high shelf, then a high-pass (two biquads)
SHELF = ([1.53512485958697, -2.69169618940638, 1.19839281085285], [1.0, -1.69065929318241, 0.73248077421585])
HPF = ([1.0, -2.0, 1.0], [1.0, -1.99004745483398, 0.99007225036621])


def response(b, a, f):
    z = np.exp(-1j * 2 * np.pi * f / FS)
    return (b[0] + b[1] * z + b[2] * z * z) / (a[0] + a[1] * z + a[2] * z * z)


with sx.doc("bg-sound-loudness", W, H):
    cw = (W - 2 * 14) / 3
    row1, row2 = 0, 404
    rh = 390

    # ------------------------------------------------------------------------------------ (a) crossfades
    top = panel(0, row1, cw, rh, "a", "Crossfading a music bed", ORANGE)
    p = Plot(56, top + 20, cw - 96, 170, (0, 1), (0, 1.05))
    p.axes((0, 0.5, 1), (0, 0.5, 1), r"$u$", r"$\mathrm{gain}$")
    u = np.linspace(0, 1, 200)
    p.curve(u, np.sin(np.pi / 2 * u), ORANGE, 2.4)
    p.curve(u, np.cos(np.pi / 2 * u), ORANGE, 2.4)
    p.curve(u, u, FAINT, 1.4, dash=[4, 3])
    p.curve(u, 1 - u, FAINT, 1.4, dash=[4, 3])
    q = Plot(56, top + 236, cw - 96, 90, (0, 1), (-4, 0.5))
    q.axes((0, 0.5, 1), (-3, 0), r"$u$", r"$\mathrm{dB}$")
    q.curve(u, 10 * np.log10(np.sin(np.pi / 2 * u) ** 2 + np.cos(np.pi / 2 * u) ** 2), ORANGE, 2.4)
    q.curve(u, 10 * np.log10(np.maximum(u ** 2 + (1 - u) ** 2, 1e-9)), RED, 2.2)

    # ------------------------------------------------------------------------------------ (b) ducking
    top = panel(cw + 14, row1, cw, rh, "b", "Ducking the music under the voice", ORANGE)
    x0 = cw + 14
    t = np.arange(0, 6, 0.01)
    rng = np.random.default_rng(2)
    words = [(0.8, 1.15), (1.3, 1.7), (1.85, 2.3), (3.6, 4.0), (4.15, 4.7)]
    voice = np.full_like(t, -70.0)
    for a, b in words:
        m = (t >= a) & (t <= b)
        voice[m] = -24 + 6 * np.sin(np.pi * (t[m] - a) / (b - a)) + rng.normal(0, 1.5, m.sum())
    speech = voice > -45
    idx = np.where(speech)[0]
    hold = speech.copy()
    for i0, i1 in zip(idx[:-1], idx[1:]):
        if 1 < i1 - i0 <= 35:
            hold[i0:i1] = True
    target = np.where(hold, -8.0, 0.0)
    target = np.r_[target[15:], np.zeros(15)]                       # 0.15 s look-ahead
    g = np.zeros_like(t)
    for i in range(1, len(t)):
        tau = 0.08 if target[i] < g[i - 1] else 0.45
        g[i] = g[i - 1] + (target[i] - g[i - 1]) * (1 - math.exp(-0.01 / tau))
    pv = Plot(x0 + 44, top + 20, cw - 80, 90, (0, 6), (-70, -10))
    for a, b in words:
        sx.rect(pv.X(a), pv.y, pv.X(b) - pv.X(a), pv.h, fill=TINT[TEAL], stroke=None)
    pv.curve(t, voice, TEAL, 1.2)
    sx.line(pv.x, pv.Y(-45), pv.x + pv.w, pv.Y(-45), stroke=TEAL, width=1, dash=[3, 3])
    note("voice", pv.x, pv.y - 6, 10.5, TEAL, weight="bold")
    pg = Plot(x0 + 44, top + 150, cw - 80, 150, (0, 6), (-10, 1.5))
    pg.axes((0, 2, 4, 6), (-8, 0), r"$t\,(\mathrm{s})$", None)
    pg.curve(t, target, FAINT, 1.6, dash=[4, 3])
    pg.curve(t, g, ORANGE, 2.6)
    note("target", pg.x + pg.w, pg.y - 6, 10, DIM, anchor="right")
    note("music gain", pg.x + pg.w, float(pg.Y(-9.2)), 10.5, ORANGE, anchor="right", weight="bold")

    # ------------------------------------------------------------------------------------ (c) K-weighting
    top = panel(2 * (cw + 14), row1, cw, rh, "c", "K-weighting: loudness as heard", BLUE)
    x0 = 2 * (cw + 14)
    f = np.logspace(np.log10(10), np.log10(20000), 400)
    hk = response(*SHELF, f) * response(*HPF, f)
    db = 20 * np.log10(np.abs(hk))
    pk = Plot(x0 + 50, top + 24, cw - 86, 230, (1, np.log10(20000)), (-12, 6))
    for fv, lab in ((10, "10"), (100, "100"), (1000, "1k"), (10000, "10k")):
        note(lab, float(pk.X(np.log10(fv))), pk.y + pk.h + 16, 10.5, DIM, anchor="center")
    for v in (-12, -6, 0, 4):
        note(f"{v:+d}" if v else "0", pk.x - 6, float(pk.Y(v)) + 4, 10.5, DIM, anchor="right")
    pk.curve(np.log10(f), np.clip(db, -12, 6), BLUE, 2.6)
    note("Hz", pk.x + pk.w + 4, pk.y + pk.h + 4, 10.5, DIM)
    note("high-pass 38 Hz", float(pk.X(2.0)), float(pk.Y(-10.0)), 10, BLUE, weight="bold")

    # ------------------------------------------------------------------------------------ (d) gating
    top = panel(0, row2, cw, H - row2, "d", "Integrated loudness, gated twice", BLUE)
    rng = np.random.default_rng(9)
    n = 40
    blocks = np.r_[rng.normal(-17, 2.5, 14), np.full(5, -85.0), rng.normal(-30, 2, 6), rng.normal(-16, 2.5, 15)]
    pb = Plot(56, top + 26, cw - 90, 230, (0, n), (-50, -5))
    pb.axes((0, 10, 20, 30, 40), (-40, -30, -20, -10), r"$\mathrm{block}$", r"$\mathrm{LUFS}$", grid=False)
    above = blocks > -70
    mean1 = 10 * np.log10(np.mean(10 ** (blocks[above] / 10)))
    rel = mean1 - 10
    keep = above & (blocks > rel)
    integ = 10 * np.log10(np.mean(10 ** (blocks[keep] / 10)))
    for i, v in enumerate(blocks):
        col = BLUE if keep[i] else (FAINT if v > -70 else GRID)
        vv = max(v, -50)
        sx.rect(pb.X(i + 0.12), pb.Y(vv), pb.X(0.76) - pb.X(0), pb.Y(-50) - pb.Y(vv), fill=col, stroke=None)
    for v, lab, col in ((rel, f"gate {rel:.1f}", RED), (integ, f"integrated {integ:.1f}",
                                                                             GREEN)):
        sx.line(pb.x, pb.Y(v), pb.x + pb.w, pb.Y(v), stroke=col, width=1.6, dash=[5, 3] if col == RED else None)
        ly = top + 318 if col == RED else top + 300
        sx.line(40, ly - 4, 60, ly - 4, stroke=col, width=1.6, dash=[5, 3] if col == RED else None)
        note(lab, 66, ly, 10.5, col, weight="bold")

    # ------------------------------------------------------------------------------------ (e) true peak
    top = panel(cw + 14, row2, cw, H - row2, "e", "True peak: the crest between samples", PLUM)
    x0 = cw + 14
    fs = 8.0                                         # a tone at fs/4, sampled 45° off its crests
    tt = np.linspace(0, 2.0, 600)
    sig = np.sin(2 * np.pi * tt + np.pi / 4)
    ts = np.arange(0, 2.0001, 1 / 4)
    ss = np.sin(2 * np.pi * ts + np.pi / 4)
    pt = Plot(x0 + 40, top + 30, cw - 70, 200, (0, 2), (-1.15, 1.15))
    sx.line(pt.x, pt.Y(0), pt.x + pt.w, pt.Y(0), stroke=GRID, width=0.8)
    for v, col in ((1.0, PLUM), (np.max(np.abs(ss)), RED)):
        sx.line(pt.x, pt.Y(v), pt.x + pt.w, pt.Y(v), stroke=col, width=1.1, dash=[4, 3])
    pt.curve(tt, sig, PLUM, 2.2)
    for a, b in zip(ts, ss):
        sx.line(pt.X(a), pt.Y(0), pt.X(a), pt.Y(b), stroke=INK, width=1)
        pt.point(a, b, INK, 3.6)
    sx.line(x0 + 40, top + 246, x0 + 60, top + 246, stroke=PLUM, width=1.1, dash=[4, 3])
    note("true peak 0 dBTP", x0 + 66, top + 250, 10.5, PLUM, weight="bold")
    note(f"samples {20 * np.log10(np.max(np.abs(ss))):.1f} dBFS", x0 + 216, top + 250, 10.5, RED, weight="bold")
    sx.line(x0 + 190, top + 246, x0 + 210, top + 246, stroke=RED, width=1.1, dash=[4, 3])

    # ------------------------------------------------------------------------------------ (f) the limiter
    top = panel(2 * (cw + 14), row2, cw, H - row2, "f", "Look-ahead limiter at −1 dBTP", PLUM)
    x0 = 2 * (cw + 14)
    t = np.arange(0, 0.4, 1 / FS * 10)
    env = 0.55 + 0.75 * np.exp(-((t - 0.15) / 0.008) ** 2) + 0.5 * np.exp(-((t - 0.24) / 0.012) ** 2)
    lim = 10 ** ((-1 - 0.5) / 20)
    need = np.minimum(1, lim / env)
    ahead = int(0.005 * FS / 10)
    gmin = np.array([need[i:i + ahead + 1].min() for i in range(len(need))])
    gg = np.ones_like(gmin)
    a_rel = 1 - math.exp(-1 / (0.08 * FS / 10))
    for i in range(len(t)):
        prev = gg[i - 1] if i else 1.0
        gg[i] = gmin[i] if gmin[i] < prev else prev + (1 - prev) * a_rel
    pl = Plot(x0 + 46, top + 30, cw - 80, 140, (0, 0.4), (0, 1.35))
    pl.curve(t, env, FAINT, 1.8)
    pl.curve(t, env * gg, PLUM, 2.4)
    sx.line(pl.x, pl.Y(lim), pl.x + pl.w, pl.Y(lim), stroke=RED, width=1.2, dash=[4, 3])
    note("ceiling − 0.5 dB", pl.x + pl.w, float(pl.Y(lim)) - 6, 10.5, RED, anchor="right", weight="bold")
    note("in", pl.x + 4, float(pl.Y(1.25)), 10.5, DIM)
    pg2 = Plot(x0 + 46, top + 200, cw - 80, 80, (0, 0.4), (-6, 0.5))
    pg2.axes((0, 0.1, 0.2, 0.3, 0.4), (-6, -3, 0), r"$t\,(\mathrm{s})$", r"$\mathrm{dB}$", grid=False)
    pg2.curve(t, 20 * np.log10(gg), PLUM, 2.4)
