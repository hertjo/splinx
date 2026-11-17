import wave

import numpy as np
from splinx import draw as sx

# The waveform pyramid of a real line of narration (the neural voice reading it), computed as the app does:
# level 0 keeps the min, max and mean square of every 32 frames; each level above merges pairs of buckets. A pixel
# column reads the coarsest level whose buckets are no wider than it, so every zoom costs the same per column.
INK, DIM, FAINT, BLUE = "#16143C", "#6B6F86", "#C9CCDA", "#4757D6"
BASE = 32

with wave.open(sx.speak("Take a single atom. It might decay in the next second, or wait for a thousand years.", "am_onyx", 165)) as f:
    rate = f.getframerate()
    x = np.frombuffer(f.readframes(f.getnframes()), "<i2").astype(float) / 32768


def pyramid(x):
    n = -(-len(x) // BASE)
    b = np.pad(x, (0, n * BASE - len(x))).reshape(n, BASE)
    levels = [(b.min(1), b.max(1), (b ** 2).mean(1))]
    while len(levels[-1][0]) > 1:
        lo, hi, sq = levels[-1]
        m = len(lo) // 2 * 2
        nxt = (np.minimum(lo[:m:2], lo[1:m:2]), np.maximum(hi[:m:2], hi[1:m:2]), (sq[:m:2] + sq[1:m:2]) / 2)
        if len(lo) % 2:
            nxt = tuple(np.append(a, b[-1]) for a, b in zip(nxt, (lo, hi, sq)))
        levels.append(nxt)
    return levels


LV = pyramid(x)


def column(a, b):
    """min, max, rms of frames a..b from the coarsest level fine enough (the samples below one bucket)."""
    span = b - a
    if span < BASE:
        s = x[int(a):max(int(np.ceil(b)), int(a) + 1)]
        return s.min(), s.max(), np.sqrt((s ** 2).mean()), -1
    k = min(int(np.floor(np.log2(span / BASE))), len(LV) - 1)
    size = BASE << k
    i0, i1 = int(a // size), max(int(np.ceil(b / size)), int(a // size) + 1)
    lo, hi, sq = (v[i0:i1] for v in LV[k])
    return lo.min(), hi.max(), np.sqrt(sq.mean()), k


PEAK = max(np.abs(x).max(), 1e-6)


def db(v):
    """Display height: amplitude relative to the line's peak, raised to 0.6, so loud and quiet syllables differ
    and pauses stay visible."""
    return min(abs(v) / PEAK, 1.0) ** 0.6


def strip(x0, y, w, h, a, b, cols, label):
    """A waveform of frames a..b in `cols` columns: peaks mirrored (light), RMS inside (strong)."""
    per = (b - a) / cols
    used = set()
    for c in range(cols):
        lo, hi, rms, k = column(a + c * per, a + (c + 1) * per)
        used.add(k)
        p, r = db(max(abs(lo), abs(hi))) * h / 2, db(rms) * h / 2
        cx = x0 + (c + 0.5) * w / cols
        sx.line(cx, y - p, cx, y + p, stroke="#AEB6EE", width=w / cols * 0.62)
        if r > 0:
            sx.line(cx, y - r, cx, y + r, stroke=BLUE, width=w / cols * 0.62)
    sx.rect(x0, y - h / 2, w, h, fill=None, stroke=FAINT, width=0.7)
    k = max(used)
    src = "the samples" if k < 0 else f"level {k}, {BASE << k:,} frames a bucket"
    sx.text(label, x0, y - h / 2 - 8, 12, INK)
    sx.text(src, x0 + w, y - h / 2 - 8, 11, DIM, anchor="right")


W = 470
n = len(x)
# the loudest stretch of about 0.45 s (a stressed word), found from the signal
win = int(0.45 * rate)
env = np.convolve(x ** 2, np.ones(win) / win, mode="valid")
a1 = int(np.argmax(env)); b1 = a1 + win
# inside it, the 22 ms with the strongest voicing: a few periods of the voice
w2 = int(0.022 * rate)
e2 = np.convolve(x[a1:b1] ** 2, np.ones(w2) / w2, mode="valid")
a2 = a1 + int(np.argmax(e2)); b2 = a2 + w2


def samples(x0, y, w, h, a, b, label):
    """The samples themselves, with the level-0 buckets (32 frames: min to max) behind them."""
    peak = max(np.abs(x[a:b]).max(), 1e-6)
    sy = lambda v: y - v / peak * h * 0.46
    for i in range(a - a % BASE, b, BASE):
        lo, hi = x[max(i, a):min(i + BASE, b)].min(), x[max(i, a):min(i + BASE, b)].max()
        xa = x0 + w * (max(i, a) - a) / (b - a); xb = x0 + w * (min(i + BASE, b) - a) / (b - a)
        sx.rect(xa + 0.4, sy(hi), xb - xa - 0.8, sy(lo) - sy(hi), fill="#E8EBFB", stroke=None)
    pts = [(x0 + w * (i - a) / (b - a), sy(x[i])) for i in range(a, b)]
    sx.polyline(pts, stroke=BLUE, width=1.1)
    sx.line(x0, y, x0 + w, y, stroke=FAINT, width=0.6)
    sx.rect(x0, y - h / 2, w, h, fill=None, stroke=FAINT, width=0.7)
    sx.text(label, x0, y - h / 2 - 8, 12, INK)
    sx.text(f"{b - a:,} samples; shaded: one bucket each, 32 frames", x0 + w, y - h / 2 - 8, 11, DIM, anchor="right")


with sx.doc("bg-waveform-peaks", 760, 330):
    strip(40, 70, W, 60, 0, n, 236, f"the whole line, {n / rate:.1f} s in 236 columns")
    strip(40, 170, W, 60, a1, b1, 236, "one word, zoomed in")
    samples(40, 270, W, 60, a2, b2, f"{1000 * w2 / rate:.0f} ms of one vowel")
    for (ya, yb, a, b, A, B) in ((100, 118, a1, b1, 0, n), (200, 218, a2, b2, a1, b1)):
        xa, xb = 40 + W * (a - A) / (B - A), 40 + W * (b - A) / (B - A)
        sx.line(xa, ya, 40, yb, stroke=FAINT, width=0.8, dash=[2, 2])
        sx.line(xb, ya, 40 + W, yb, stroke=FAINT, width=0.8, dash=[2, 2])
    # the pyramid: how many buckets each level holds
    sx.text("the pyramid", 560, 40, 12, INK)
    for k, (lo, _, _) in enumerate(LV[:9]):
        y = 62 + 26 * k
        w = 150 * len(lo) / len(LV[0][0])
        sx.rect(560, y, max(w, 1.5), 12, fill="#E3E6FA", stroke=BLUE, width=0.6)
        sx.text(f"{k}", 552, y + 6, 10.5, DIM, anchor="right", valign="middle")
        sx.text(f"{len(lo):,}", 566 + max(w, 1.5), y + 6, 10.5, DIM, valign="middle")
    total = sum(len(v[0]) for v in LV)
    sx.text(f"{total:,} buckets in {len(LV)} levels", 560, 62 + 26 * 9 + 6, 11, DIM)
    sx.text(f"for {n:,} samples", 560, 62 + 26 * 9 + 22, 11, DIM)
