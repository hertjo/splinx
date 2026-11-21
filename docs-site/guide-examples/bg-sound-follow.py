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
# A sound tied to a word, end to end: (a) the chain from the voice take to the sample the sound starts on, with the
# numbers of a real line; (b) the line said twice, its word markers and the whoosh tied to "answers" moving with
# them; (c) where it lands: 30 frames a second and 48 000 samples a second meet every 1 600 samples.
W, H = 1180, 780
FS, FPS = 48000, 30
LINE = "Then the model answers every question you ask"
WORDS = LINE.split(" ")
C = len(LINE)
starts = []
c = 0
for w in WORDS:
    starts.append(c)
    c += len(w) + 1
K = WORDS.index("answers")
DELTA = 0.12
TAKES = [(0.6, 3.2, "take 1"), (0.6, 4.4, "take 2, said slower")]


def word_time(ts, te, k):
    return ts + (te - ts) * starts[k] / C


def speechy(ts, te, n=4000, seed=3):
    """A speech-like envelope over the line: one bump per word, sized by its length."""
    t = np.linspace(0, 5, n)
    env = np.zeros_like(t)
    rng = np.random.default_rng(seed)
    for k, w in enumerate(WORDS):
        a = word_time(ts, te, k)
        b = ts + (te - ts) * (starts[k] + len(w)) / C
        m = (t >= a) & (t <= b)
        u = (t[m] - a) / max(b - a, 1e-6)
        env[m] = np.sin(np.pi * u) ** 0.7 * (0.55 + 0.45 * rng.random())
    wob = 0.75 + 0.25 * np.sin(2 * np.pi * 37 * t) * np.sin(2 * np.pi * 5.3 * t)
    return t, env * wob


with sx.doc("bg-sound-follow", W, H):
    # ---------------------------------------------------------------------------------------------- (a) the chain
    top = panel(0, 0, W, 196, "a", "From a voice take to the sample a sound starts on", TEAL)
    ts, te, _ = TAKES[1]
    tk = word_time(ts, te, K)
    tc = max(0.0, tk + DELTA)
    samp = round(tc * FS)
    steps = [("voice take", r"$T_s, T_e$", f"{ts:g} s to {te:g} s", INK),
             ("word marker", r"$t_k = T_s + (T_e-T_s)\,\frac{c_k}{C}$", f"answers: {starts[K]}/{C} → {tk:.3f} s", TEAL),
             ("the cue", r"$t = \max(0,\ t_m^{(n)} + \delta)$", f"δ = {DELTA:g} s → {tc:.3f} s", ORANGE),
             ("the sample", r"$s = \mathrm{round}(t\, f_s)$", f"f_s = 48 kHz → {samp:,}", BLUE)]
    bw, gap = 262, 22
    for i, (name, f, ex, col) in enumerate(steps):
        x = 22 + i * (bw + gap)
        sx.rect(x, top + 6, bw, 120, radius=10, fill=WHITE, stroke=FAINT, width=1, shadow={"x": 0, "y": 2, "blur": 6,
                                                                                            "opacity": 14})
        sx.rect(x, top + 16, 3.5, 100, radius=1.7, fill=col, stroke=None)
        note(name, x + 16, top + 30, 12.5, INK, weight="bold")
        tex(f, x + bw / 2 + 4, top + 70, 14, col, anchor="center")
        note(ex, x + bw / 2 + 4, top + 108, 11, DIM, anchor="center")
        if i < 3:
            sx.arrow((x + bw + 3, top + 66), (x + bw + gap - 3, top + 66), col=DIM, w=1.4, head=6)
    note("Every step is recomputed whenever the sound is placed (Sound lane, playback, export), so nothing downstream "
         "stores a time that could go stale.", W / 2, 186, 11, DIM, anchor="center")

    # ------------------------------------------------------------------------------------- (b) the line said twice
    top = panel(0, 210, W, 342, "b", "Re-voiced: the word moves, the marker moves, the sound moves", TEAL)
    p = Plot(140, top, 1010, 10, (0, 5), (0, 1))
    for r, (ts_, te_, name) in enumerate(TAKES):
        y = top + 26 + r * 150
        t, env = speechy(ts_, te_)
        X = p.X(t)
        curve(list(zip(X, y + 26 - 24 * env)), "#9AA7C7", 1.0)
        curve(list(zip(X, y + 26 + 24 * env)), "#9AA7C7", 1.0)
        sx.line(p.X(0), y + 26, p.X(5), y + 26, stroke=GRID, width=0.8)
        note(name, 126, y + 30, 11.5, TEAL, anchor="right", weight="bold")
        note(f"{te_ - ts_:.1f} s", 126, y + 46, 10.5, DIM, anchor="right")
        for k, w in enumerate(WORDS):
            x = float(p.X(word_time(ts_, te_, k)))
            hot = k == K
            sx.line(x, y - 6, x, y + 58, stroke=ORANGE if hot else FAINT, width=1.6 if hot else 1)
            note(w, x + 2, y - 10, 10, ORANGE if hot else DIM, weight="bold" if hot else "regular")
        a = word_time(ts_, te_, K)
        x0 = float(p.X(a + DELTA))
        sx.rect(x0, y + 66, float(p.X(a + DELTA + 0.6)) - x0, 22, radius=5, fill=TINT[ORANGE], stroke=ORANGE, width=1)
        tt = np.linspace(0, 0.6, 200)
        wv = np.sin(np.pi * tt / 0.6) * np.sin(2 * np.pi * 40 * tt)
        curve(list(zip(p.X(a + DELTA + tt), y + 77 - 9 * wv)), ORANGE, 1.0)
        sx.line(x0, y + 58, x0, y + 66, stroke=ORANGE, width=1.2, dash=[2, 2])
        note(f"whoosh at {a + DELTA:.3f} s", float(p.X(a + DELTA + 0.66)), y + 82, 11, ORANGE, weight="bold")
        if r == 1:
            a1 = word_time(*TAKES[0][:2], K)
            sx.arrow((float(p.X(a1 + DELTA)), y - 52), (x0, y - 24), col=ORANGE, w=1.4, head=6, dash=[4, 3])
    for tv in range(6):
        note(f"{tv} s", float(p.X(tv)), top + 290, 10, DIM, anchor="center")

    # -------------------------------------------------------------------------------------- (c) frames and samples
    top = panel(0, 566, W, H - 566, "c", "Where it lands: frames and samples share a grid", BLUE)
    f0 = math.floor(tc * FPS) - 1
    q = Plot(60, top + 30, 1060, 70, (f0 / FPS, (f0 + 2.6) / FPS), (0, 1))
    for j in range(f0, f0 + 3):
        x = float(q.X(j / FPS))
        sx.line(x, q.y - 6, x, q.y + 60, stroke=INK, width=1.6)
        note(f"frame {j}  =  sample {j * FS // FPS:,}", x + 6, q.y - 10, 10.5, INK, weight="bold")
    for s_ in range(f0 * 1600, int((f0 + 2.6) * 1600) + 1, 100):
        x = float(q.X(s_ / FS))
        sx.line(x, q.y + 30, x, q.y + 40, stroke=FAINT, width=0.8)
    xc = float(q.X(samp / FS))
    sx.line(xc, q.y + 10, xc, q.y + 62, stroke=ORANGE, width=2)
    point(xc, q.y + 35, ORANGE, 5)
    note(f"the whoosh's first sample: {samp:,}", xc - 8, q.y + 58, 11, ORANGE, anchor="right", weight="bold")
    tex(r"$f_s/\mathrm{fps} = 48\,000/30 = 1\,600$: every frame begins exactly on a sample", 60, q.y + 98, 13, INK)
    tex(r"a cue rounded to the nearest sample is off by at most $\frac{1}{2 f_s} \approx 10.4\,\mu\mathrm{s}$; "
        r"ticks every 100 samples", 60, q.y + 124, 13, DIM)
