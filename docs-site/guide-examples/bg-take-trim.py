import os
import subprocess
import wave

import numpy as np
import scipy.io.wavfile
from scipy.signal import resample_poly
from splinx import draw as sx
from splinx.anim import speech
from splinx.client import find_cli

# Silence trimming of a take, by the app's own code (splinx-cli audio clean, high-pass on, trim on). The take is a
# line read by the neural voice at 48 kHz with 0.9 s of room tone before it and 1.1 s after (hiss at about
# -50 dBFS). The level is read every 10 ms; the threshold lies between the quiet frames (10th percentile) and the
# speech (95th): max(p10 + 8, p95 - 40) dB, at most p95 - 6. The first and last frames above it, widened by the
# 0.15 s margin, are kept; the range printed by the command is drawn and checked against this.
INK, DIM, FAINT, BLUE, ORANGE, WAVE = "#16143C", "#6B6F86", "#C9CCDA", "#3B5BDB", "#E8590C", "#AEB6EE"
R = 48_000
cli = os.environ.get("SPLINX_CLI") or find_cli()

with wave.open(speech.speak("Take a single atom. It might decay in the next second, or wait for a thousand years.",
                            "am_onyx")) as f:
    voice = resample_poly(np.frombuffer(f.readframes(f.getnframes()), "<i2") / 32768, R // f.getframerate(), 1)
take = np.concatenate([np.zeros(int(0.9 * R)), voice, np.zeros(int(1.1 * R))])
hiss = np.convolve(np.random.default_rng(7).standard_normal(len(take)), [0.6, 0.3, 0.1], mode="same")
take += hiss * 10 ** (-50 / 20) / np.sqrt(np.mean(hiss ** 2))
with wave.open("take.wav", "wb") as f:
    f.setnchannels(1), f.setsampwidth(2), f.setframerate(R)
    f.writeframes((np.clip(take, -1, 1) * 32767).astype("<i2").tobytes())

out = subprocess.run([cli, "audio", "clean", "take.wav", "trimmed.wav"], check=True, capture_output=True, text=True)
import json
kept = json.loads(out.stdout)["kept"]
subprocess.run([cli, "audio", "clean", "take.wav", "hp.wav", "--no-trim"], check=True, capture_output=True)
x = scipy.io.wavfile.read("hp.wav")[1].astype(float)   # high-passed, as the trim sees it
T = len(x) / R

db = 20 * np.log10(np.array([np.sqrt(np.mean(c ** 2)) for c in np.array_split(x, np.arange(480, len(x), 480))]) + 1e-9)
s = np.sort(db)
p10, p95 = s[len(s) // 10], s[len(s) * 95 // 100]
thr = min(max(p10 + 8, p95 - 40), p95 - 6)
above = np.flatnonzero(db > thr)
first, last = above[0] * 0.01, (above[-1] + 1) * 0.01
assert abs(first - 0.15 - kept[0]) < 0.011 and abs(last + 0.15 - kept[1]) < 0.011, (first, last, kept)
print(f"p10 {p10:.1f}, p95 {p95:.1f}, threshold {thr:.1f} dBFS; kept {kept}")

X0, W = 62, 600
X = lambda t: X0 + W * t / T
WY, WH = 46, 90           # the waveform
LY, LH = 178, 110         # the level
with sx.doc("bg-take-trim", X0 + W + 30, LY + LH + 56):
    # the kept range, behind both panels
    for y0, h in ((WY, WH), (LY, LH)):
        sx.rect(X(kept[0]), y0, X(kept[1]) - X(kept[0]), h, fill="#EEF1FB", stroke=None)
    sx.text(f"kept: {kept[0]:.2f} to {kept[1]:.2f} s", (X(kept[0]) + X(kept[1])) / 2, WY - 8, 12, BLUE, anchor="center")
    sx.text("take, high-passed", X0, WY - 8, 12, INK)
    # waveform: min and max per column
    cols = 600
    edges = np.linspace(0, len(x), cols + 1).astype(int)
    peak = np.abs(x).max()
    for c in range(cols):
        seg = x[edges[c]:edges[c + 1]]
        cx = X0 + (c + 0.5) * W / cols
        sx.line(cx, WY + WH / 2 - seg.max() / peak * WH / 2, cx, WY + WH / 2 - seg.min() / peak * WH / 2,
                stroke=BLUE if kept[0] <= (edges[c] / R) <= kept[1] else WAVE, width=W / cols * 1.1)
    # the level, the percentiles and the threshold
    top, bot = 0.0, -70.0
    Y = lambda d: LY + LH * (top - np.clip(d, bot, top)) / (top - bot)
    for d in (0, -30, -60):
        sx.line(X0, Y(d), X0 + W, Y(d), stroke=FAINT, width=0.5)
        sx.text(f"{d}".replace("-", "−"), X0 - 8, Y(d), 10.5, DIM, anchor="right", valign="middle")
    sx.text("dBFS", X0 - 8, LY - 13, 10.5, DIM, anchor="right")
    sx.text("level every 10 ms", X0, LY - 8, 12, INK)
    sx.polyline(np.c_[X0 + W * (np.arange(len(db)) + 0.5) * 0.01 / T, Y(db)], stroke=INK, width=1.0)
    for v, col, label in ((p95, DIM, "speech (95th percentile)"), (thr, ORANGE, "threshold"), (p10, DIM, "room tone (10th percentile)")):
        sx.line(X0, Y(v), X0 + W, Y(v), stroke=col, width=1.1 if col == ORANGE else 0.8, dash=None if col == ORANGE else [3, 2])
    # labels in the room tone after the line, clear of the curve
    tx = X(T) - 4
    sx.text(f"p95, speech: −{-p95:.0f}", tx, Y(p95) - 4, 11, DIM, anchor="right")
    sx.text(f"threshold: −{-thr:.0f}", tx, Y(thr) - 4, 11, ORANGE, anchor="right")
    sx.text(f"p10, room tone: −{-p10:.0f}", tx, Y(p10) + 12, 11, DIM, anchor="right")
    # first and last frame above, and the margins
    for t, m in ((first, kept[0]), (last, kept[1])):
        sx.line(X(t), LY, X(t), LY + LH, stroke=ORANGE, width=0.9, dash=[2, 2])
    sx.text("0.15 s", (X(first) + X(kept[0])) / 2, LY + LH + 12, 10, BLUE, anchor="center")
    sx.text("0.15 s", (X(last) + X(kept[1])) / 2, LY + LH + 12, 10, BLUE, anchor="center")
    yb = LY + LH + 20
    sx.line(X0, yb, X0 + W, yb, stroke=INK, width=0.9)
    for s_ in range(0, int(T) + 1):
        sx.line(X(s_), yb, X(s_), yb + 4, stroke=INK, width=0.9)
        sx.text(f"{s_} s", X(s_), yb + 17, 11, DIM, anchor="center")
