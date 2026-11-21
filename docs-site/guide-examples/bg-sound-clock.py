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
_axes0 = Plot.axes
Plot.axes = lambda self, *a, **k: _axes0(self, *a, **{**k, "grid": False})
# Sound as the clock: (a) how the app reads the position being heard from the audio thread's blocks; (b) a 90 ms
# stall of the app with three ways to drive the picture; (c) two quartz clocks drifting apart over a long take.
W, H = 1180, 890
FS = 48000
BLOCK = 512                     # frames per audio callback
LAT = 0.020                     # output latency (s)
UI = 1 / 60

with sx.doc("bg-sound-clock", W, H):
    # ------------------------------------------------------------------------------------------ (a) reading it
    top = panel(0, 0, W, 430, "a", "Reading the clock: the frame shown is the sample being heard", BLUE)
    p = Plot(80, top + 40, 1040, 230, (0, 70), (0, 70))       # wall time (ms) → timeline position (ms)
    p.axes((0, 10, 20, 30, 40, 50, 60, 70), (0, 20, 40, 60), r"$t_{\mathrm{now}}\,(\mathrm{ms})$", None)
    tex(r"$p\,(\mathrm{ms})$", 44, float(p.Y(35)), 12, DIM, anchor="center")
    bms = BLOCK / FS * 1000
    # audio blocks: written at τ_k, holding timeline frames from p_k
    k = 0
    while k * bms < 70:
        x0, x1 = float(p.X(k * bms)), float(p.X(min((k + 1) * bms, 70)))
        sx.rect(x0 + 1, p.y - 30, x1 - x0 - 2, 16, radius=3, fill=TINT[TEAL], stroke=TEAL, width=0.8)
        note(f"block {k}", (x0 + x1) / 2, p.y - 18, 9.5, TEAL, anchor="center")
        k += 1
    note("the audio thread writes a block of 512 frames every 10.7 ms, stamping when (τ) and from which frame (p₀)",
         80, p.y - 38, 10.5, TEAL)
    t = np.linspace(0, 70, 400)
    heard = np.clip(t - LAT * 1000, 0, None)
    p.curve(t, t, FAINT, 1.4, dash=[4, 3])
    p.curve(t, heard, BLUE, 2.6)
    # UI frames: each reads p = p0 + (now − τ)·s − ℓ from the last stamped block
    for i in range(1, 5):
        now = i * UI * 1000
        kk = int(now // bms)
        tau = kk * bms
        p0 = kk * bms
        est = p0 + (now - tau) - LAT * 1000
        sx.line(p.X(now), p.y + p.h, p.X(now), p.Y(max(est, 0)), stroke=ORANGE, width=1, dash=[2, 2])
        p.point(now, max(est, 0), ORANGE, 4.8)
    note("written (block start)", float(p.X(46)), float(p.Y(56)), 10.5, DIM)
    note("heard = written − latency ℓ", float(p.X(50)), float(p.Y(22)), 11, BLUE, weight="bold")
    note("each screen refresh (60 Hz) reads one point", float(p.X(2)), float(p.Y(62)), 11, ORANGE, weight="bold")
    sx.line(p.X(62), p.Y(62), p.X(62), p.Y(42), stroke=INK, width=1.2)
    note("ℓ = 20 ms", float(p.X(62)) + 6, float(p.Y(52)), 10.5, INK, weight="bold")
    tex(r"$p = \dfrac{p_0 + \big((t_{\mathrm{now}}-\tau)\,f_s - \ell\big)\, s}{f_s},\qquad "
        r"t_{\mathrm{now}}-\tau \le 100\ \mathrm{ms}$", W / 2, top + 330, 15, INK, anchor="center")
    note("p₀: frame at the start of the last block · τ: when it was made · s: speed · ℓ: output latency (frames) · "
         "the 100 ms cap stops a sleeping app from running ahead", W / 2, top + 368, 10.5, DIM, anchor="center")

    # ------------------------------------------------------------------------------------------- (b) a stall
    top = panel(0, 444, 744, H - 444, "b", "The app stalls for 90 ms: what you see minus what you hear", ORANGE)
    q = Plot(70, top + 40, 640, 260, (0, 1.0), (-20, 110))
    q.axes((0, 0.25, 0.5, 0.75, 1.0), (0, 50, 100), r"$t\,(\mathrm{s})$", r"$\mathrm{offset}\,(\mathrm{ms})$")
    sx.rect(q.X(0.4), q.y, q.X(0.49) - q.X(0.4), q.h, fill=TINT[RED], stroke=None)
    note("stall", float(q.X(0.445)), q.y + 14, 10.5, RED, anchor="center", weight="bold")
    # simulate 60 Hz refreshes with a stall from 0.40 to 0.49 s
    times, a_off, f_off = [], [], []
    tt, pic_frames = 0.0, 0
    while tt <= 1.0:
        times.append(tt)
        a_off.append(0.0)                                          # audio clock: shows the frame being heard
        f_off.append((pic_frames * UI - tt) * 1000)                # frame counter: one frame per refresh
        pic_frames += 1
        tt += UI if not (0.40 <= tt < 0.49) else 0.09
    times, a_off, f_off = map(np.array, (times, a_off, f_off))
    # just before the stall ends the audio-led picture shows the old frame: offset up to the stall, then 0
    a_plot_t = np.r_[times[times < 0.40], 0.40, 0.49, 0.49, times[times > 0.49]]
    a_plot_v = np.r_[a_off[times < 0.40], 0, -90 * 0, 0, a_off[times > 0.49]]
    q.curve(times, -f_off, RED, 2.4)
    stale = np.linspace(0.40, 0.49, 20)
    q.curve(np.r_[times[times < 0.40], stale, times[times >= 0.49]],
            np.r_[a_off[times < 0.40], (stale - 0.40) * 1000, a_off[times >= 0.49]], BLUE, 2.6)
    note("audio clock: lags only while the app can't draw,", float(q.X(0.56)), float(q.Y(36)), 11, BLUE, weight="bold")
    note("then jumps to the sample being heard (skips 5 frames)", float(q.X(0.56)), float(q.Y(25)), 11, BLUE)
    note("frame counter: behind by the stall for good", float(q.X(0.56)), float(q.Y(90)), 11, RED, weight="bold")
    note("sound never waits for the picture: a late sample is a click everyone hears,", 372, H - 40, 10.5,
         anchor="center")
    note("a skipped frame at 30 fps is hardly seen", 372, H - 24, 10.5, anchor="center")

    # ------------------------------------------------------------------------------------------- (c) drift
    top = panel(758, 444, W - 758, H - 444, "c", "Two quartz clocks", PLUM)
    r = Plot(808, top + 40, 330, 260, (0, 20), (0, 70))
    r.axes((0, 5, 10, 15, 20), (0, 20, 45, 60), r"$\mathrm{min}$", r"$\mathrm{ms}$")
    m = np.linspace(0, 20, 100)
    sx.rect(r.x, r.Y(45), r.w, r.Y(0) - r.Y(45), fill=TINT[GREEN], stroke=None)
    note("lip sync holds (sound late < 45 ms)", r.x + 8, float(r.Y(45)) + 16, 10, GREEN, weight="bold")
    for ppm, col in ((25, PLUM), (50, ORANGE)):
        r.curve(m, m * 60 * ppm * 1e-6 * 1000, col, 2.4)
        note(f"{ppm} ppm", float(r.X(10)), float(r.Y(10 * 60 * ppm * 1e-3)) - 10, 10.5, col, anchor="right",
             weight="bold")
    tex(r"$\Delta t = \varepsilon\, t:\ 50\cdot 10^{-6}\times 600\,\mathrm{s} = 30\,\mathrm{ms}$", 973, H - 52, 12.5,
        INK, anchor="center")
    note("a wall-clock playhead drifts off the sound; the audio clock can't", 973, H - 24, 10.5, anchor="center")
