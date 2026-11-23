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


# ---- analysis shared by the pronunciation figures (numpy only)
import numpy as np
import soundfile as sf
from scipy.signal import resample_poly

SR = 16000


def load(path):
    x, r = sf.read(path, dtype="float64", always_2d=True)
    x = x.mean(1)
    if r != SR:
        g = np.gcd(int(r), SR)
        x = resample_poly(x, SR // g, int(r) // g)
    return x


def stft(x, win=400, hop=160, n=512):
    """|X(m, k)|² of Hann-windowed frames: 25 ms windows every 10 ms, 512-point FFT."""
    w = np.hanning(win)
    m = 1 + max(0, (len(x) - win) // hop)
    F = np.stack([x[i * hop:i * hop + win] * w for i in range(m)])
    return np.abs(np.fft.rfft(F, n)) ** 2


def mel_bank(nb=40, n=512, fmax=8000.0):
    def mel(f):
        return 2595 * np.log10(1 + f / 700)

    def hz(m):
        return 700 * (10 ** (m / 2595) - 1)
    edges = hz(np.linspace(mel(0), mel(fmax), nb + 2))
    f = np.linspace(0, SR / 2, n // 2 + 1)
    B = np.zeros((nb, len(f)))
    for i in range(nb):
        a, c, b = edges[i], edges[i + 1], edges[i + 2]
        B[i] = np.clip(np.minimum((f - a) / (c - a), (b - f) / (b - c)), 0, None)
    return B, edges


def db(P, floor=-70):
    d = 10 * np.log10(P + 1e-12)
    return np.maximum(d - d.max(), floor)


def f0(x, hop=160, win=640, lo=70, hi=400):
    """Pitch by the normalised difference function (YIN), 10 ms steps; NaN where unvoiced."""
    out = []
    t0, t1 = SR // hi, SR // lo
    for i in range(0, len(x) - win - t1, hop):
        s = x[i:i + win + t1]
        d = np.array([np.sum((s[:win] - s[t:t + win]) ** 2) for t in range(t1 + 1)])
        cm = d[1:] * np.arange(1, t1 + 1) / np.maximum(np.cumsum(d[1:]), 1e-12)
        cand = np.flatnonzero(cm[t0 - 1:] < 0.15)
        e = np.sqrt(np.mean(s[:win] ** 2))
        if len(cand) and e > 0.01:
            k = cand[0] + t0 - 1
            while k + 1 < len(cm) and cm[k + 1] < cm[k]:
                k += 1
            out.append(SR / (k + 1))
        else:
            out.append(np.nan)
    return np.array(out)


def dtw(A, B):
    """Dynamic time warping of feature rows A, B (cosine distance); the path [(i, j)]."""
    An = A / (np.linalg.norm(A, axis=1, keepdims=True) + 1e-9)
    Bn = B / (np.linalg.norm(B, axis=1, keepdims=True) + 1e-9)
    C = 1 - An @ Bn.T
    n, m = C.shape
    D = np.full((n + 1, m + 1), np.inf)
    D[0, 0] = 0
    for i in range(1, n + 1):
        for j in range(1, m + 1):
            D[i, j] = C[i - 1, j - 1] + min(D[i - 1, j], D[i, j - 1], D[i - 1, j - 1])
    i, j, path = n, m, []
    while i and j:
        path.append((i - 1, j - 1))
        k = np.argmin([D[i - 1, j - 1], D[i - 1, j], D[i, j - 1]])
        i, j = (i - 1, j - 1) if k == 0 else (i - 1, j) if k == 1 else (i, j - 1)
    return path[::-1]


def heat(Z, lo=None, hi=None, ink=(22, 20, 60), paper=(255, 255, 255)):
    """A value grid (rows = bottom to top) as RGB, paper (low) to ink (high)."""
    lo = Z.min() if lo is None else lo
    hi = Z.max() if hi is None else hi
    u = np.clip((Z - lo) / (hi - lo + 1e-12), 0, 1)[::-1]
    a, b = np.array(paper, float), np.array(ink, float)
    return (a + (b - a) * u[..., None]).astype(np.uint8)


def envelope(x, cols):
    """Peak |x| in each of `cols` columns."""
    k = max(1, len(x) // cols)
    n = (len(x) // k) * k
    return np.abs(x[:n]).reshape(-1, k).max(1)

# One sentence read by the voice before and after a word is learned from a recording: waveform, spectrogram (0 to
# 5 kHz) with the pitch F0 drawn over it, the word's phonemes; the recording sits between the two, stretched to the
# learned word, with the dynamic-time-warping path that matches its frames to the voice's.
import os
from splinx.anim import phonemes as ph, speech
# The recording: the owner's own, assets/pronounce-llama.wav, and the phonemes they kept after the review,
# assets/pronounce-llama.ipa. Without the recording, another voice of the neural engine (bm_george) told to say
# the word as "lˈɑːmə" stands in.
REC = "pronounce-llama.wav"
if not os.path.exists(REC):
    from splinx.anim import speech as _speech
    REC = _speech.speak("LLaMA", "bm_george", engine="kokoro", lexicon=[{"written": "LLaMA", "ipa": "lˈɑːmə"}])
WORD = "LLaMA"
LINE = "We fine-tuned LLaMA on our own data."
r = ph.recognise(REC, WORD)
if os.path.exists("pronounce-llama.ipa"):  # the reading the owner kept in the review
    r["ipa"] = open("pronounce-llama.ipa", encoding="utf-8").read().strip()
paths = {"before": speech.speak(LINE, "af_heart", engine="kokoro", lexicon=[]),
         "after": speech.speak(LINE, "af_heart", engine="kokoro", lexicon=[{"written": WORD, "ipa": r["ipa"]}])}
snd = {k: load(p) for k, p in paths.items()}
wt = {k: speech.words(p) for k, p in paths.items()}
k_word = [w["text"].strip(".,") for w in wt["before"]].index(WORD)
rec = load(REC)
rr = [p for p in r["phonemes"]]
a0, a1 = rr[0]["start"], rr[-1]["end"]
rec = rec[int(max(0, a0) * SR):int(a1 * SR)]
dur = max(len(v) for v in snd.values()) / SR
T = TimeRows(150, 1100, 0, dur)
FMAX = 5000
NB = int(FMAX / (SR / 2) * 256)


def spec_img(x):
    return heat(db(stft(x))[:, :NB].T, -65, 0, ink=(59, 91, 219))


def row(y, x, t0, t1, name, tag):
    """Wave centred on y, the spectrogram under it with F0 over it; x spans t0..t1 seconds on the page."""
    sx.text(tag, 18, y - 22, 16, INK, weight="bold")
    T.label(y, name)
    xa, xb = float(T.x(t0)), float(T.x(t1))
    env = envelope(x / np.abs(x).max(), max(50, int(xb - xa)))
    for i, v in enumerate(env):
        if v > 0.012:  # silence draws nothing
            X = xa + (xb - xa) * i / len(env)
            sx.line(X, y - 18 * v, X, y + 18 * v, stroke="#8E99BA", width=1)
    gy, gh = y + 28, 70
    T.label(gy + gh / 2 - 6, "spectrum")
    T.label(gy + gh / 2 + 8, "F0", ORANGE)
    sx.image(spec_img(x), xa, gy, xb - xa, gh, name=f"s{tag}", smooth=True)
    p = f0(x)
    tt = np.arange(len(p)) * 0.01 + 0.02
    seg = []
    for t, v in zip(tt, p):
        if np.isnan(v):
            if len(seg) > 1:
                curve(seg, ORANGE, 1.8)
            seg = []
        else:
            seg.append((xa + (xb - xa) * t / (len(x) / SR), gy + gh - gh * v / 400))
    if len(seg) > 1:
        curve(seg, ORANGE, 1.8)
    return gy, gh


def voiced(x):
    """x without trailing silence (the voice's file ends in a quiet tail)."""
    e = np.abs(x)
    last = np.flatnonzero(e > 0.01 * e.max())
    return x[:last[-1] + int(0.05 * SR)] if len(last) else x


snd = {k: voiced(v) for k, v in snd.items()}
dur = max(len(v) for v in snd.values()) / SR
T = TimeRows(150, 1100, 0, dur)
YA, YB, YC = 60, 250, 450
W, H = 1180, 616
with sx.doc("bg-pronounce-before-after", W, H):
    for tag, key, yy in (("a", "before", YA), ("c", "after", YC)):
        x = snd[key]
        w = wt[key][k_word]
        # the word: a band behind its label and wave only, its phonemes under the spectrogram
        sx.rect(float(T.x(w["start"])), yy - 34, float(T.x(w["end"]) - T.x(w["start"])), 56, radius=4,
                fill=TINT[ORANGE], stroke=None)
        gy, gh = row(yy, x, 0, len(x) / SR, key, tag)
        for ww in wt[key]:
            hot = ww is w
            sx.text(ww["text"], float(T.x(ww["start"])) + 2, yy - 22, 10.5, ORANGE if hot else DIM,
                    weight="bold" if hot else "regular")
        spoken = r["default"] if key == "before" else r["ipa"]
        sx.text(spoken, float(T.x(w["start"])) + 2, gy + gh + 18, 11, ORANGE, weight="bold")
    # b: the recording, stretched onto the learned word (its own seconds under it)
    wa = wt["after"][k_word]
    gy, gh = row(YB, rec, wa["start"], wa["end"], "recording", "b")
    xa, xb = float(T.x(wa["start"])), float(T.x(wa["end"]))
    sx.text("0", xa, YB - 22, 9.5, DIM, anchor="center")
    sx.text(f"{len(rec) / SR:.2f} s", xb, YB - 22, 9.5, DIM, anchor="center")
    sx.text("stretched", xb + 8, YB + 4, 10, DIM)
    # dynamic time warping between the recording and the learned word (log-mel frames, cosine distance)
    B, _ = mel_bank()
    xa_s = snd["after"][int(wa["start"] * SR):int(wa["end"] * SR)]
    FA = np.log(stft(rec) @ B.T + 1e-9)
    FB = np.log(stft(xa_s) @ B.T + 1e-9)
    FA -= FA.mean(0)
    FB -= FB.mean(0)
    path = dtw(FA, FB)
    da = len(rec) / SR
    for i, j in path[::max(1, len(path) // 18)]:
        x1 = float(T.x(wa["start"] + (i * 0.01 + 0.0125) / da * (wa["end"] - wa["start"])))
        x2 = float(T.x(wa["start"] + j * 0.01 + 0.0125))
        sx.line(x1, gy + gh + 4, x2, YC - 36, stroke=TEAL, width=0.9)
    T.axis(YC + 132, [round(v, 1) for v in np.arange(0, dur, 0.5)])
