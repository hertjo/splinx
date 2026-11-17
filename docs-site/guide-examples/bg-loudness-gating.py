import json
import os
import subprocess
import wave

import numpy as np
from scipy.signal import resample_poly
from splinx import draw as sx
from splinx.anim import speech
from splinx.client import find_cli

# Gated integration (BS.1770-4), measured by the app's meter (splinx-cli audio loudness --series). Two lines of the
# neural voice at 48 kHz with a pause of room tone (hiss at -50 dBFS) between them and digital silence at the ends.
# Every 400 ms block (a new one every 100 ms) has a loudness; blocks under -70 LUFS are dropped (absolute gate), then
# those more than 10 LU under the mean of the rest (relative gate). The integrated loudness is the mean power of
# the blocks left. Without the gates, the pauses would pull it down.
INK, DIM, FAINT, BLUE, ORANGE, WAVE = "#16143C", "#6B6F86", "#C9CCDA", "#3B5BDB", "#E8590C", "#AEB6EE"
R = 48_000
cli = os.environ.get("SPLINX_CLI") or find_cli()


def say(text):
    with wave.open(speech.speak(text, "am_onyx")) as f:
        return resample_poly(np.frombuffer(f.readframes(f.getnframes()), "<i2") / 32768, R // f.getframerate(), 1)


hiss = np.random.default_rng(3).standard_normal(int(2.0 * R))
hiss *= 10 ** (-50 / 20) / np.sqrt(np.mean(hiss ** 2))
x = np.concatenate([np.zeros(int(1.2 * R)), say("Take a single atom."), hiss,
                    say("It might decay in the next second, or wait for a thousand years."), np.zeros(int(1.5 * R))])
with wave.open("narration.wav", "wb") as f:
    f.setnchannels(1), f.setsampwidth(2), f.setframerate(R)
    f.writeframes((np.clip(x, -1, 1) * 32767).astype("<i2").tobytes())
m = json.loads(subprocess.run([cli, "audio", "loudness", "narration.wav", "--series"], check=True, capture_output=True,
                              text=True).stdout)
s = m["series"]
blocks = [b if b is not None else -np.inf for b in s["blocks"]]
ABS, REL, INT = s["absoluteGate"], s["relativeGate"], m["integrated"]
power = np.array([10 ** ((b + 0.691) / 10) if np.isfinite(b) else 0.0 for b in blocks])
ungated = -0.691 + 10 * np.log10(power.mean())
counted = sum(1 for b in blocks if b > ABS and b > REL)
print(f"integrated {INT}, relative gate {REL}, ungated {ungated:.2f}, {counted}/{len(blocks)} blocks")
T = len(x) / R

X0, W = 70, 600
X = lambda t: X0 + W * t / T
WY, WH = 30, 50
PY, PH = 120, 200
top, bot = -10.0, -80.0
Y = lambda d: PY + PH * (top - np.clip(d, bot, top)) / (top - bot)
with sx.doc("bg-loudness-gating", X0 + W + 150, PY + PH + 60):
    # the waveform, for orientation
    cols = 600
    edges = np.linspace(0, len(x), cols + 1).astype(int)
    pk = np.abs(x).max()
    for c in range(cols):
        seg = x[edges[c]:edges[c + 1]]
        cx = X0 + (c + 0.5) * W / cols
        sx.line(cx, WY + WH / 2 - max(seg.max(), 0.004) / pk * WH / 2, cx, WY + WH / 2 - min(seg.min(), -0.004) / pk * WH / 2,
                stroke=WAVE, width=1.1)
    sx.text("two lines of narration, room tone between them, silence at the ends", X0, WY - 10, 12, INK)
    # the grid
    for d in (-10, -30, -50, -70):
        sx.line(X0, Y(d), X0 + W, Y(d), stroke=FAINT, width=0.5)
        sx.text(f"{d}".replace("-", "−"), X0 - 8, Y(d), 10.5, DIM, anchor="right", valign="middle")
    sx.text("LUFS", X0 - 8, PY - 12, 10.5, DIM, anchor="right")
    sx.text("each 400 ms block's loudness", X0, PY - 8, 12, INK)
    # the gates and the result
    for v, col, lab, dash, dy in ((ABS, DIM, "absolute gate −70", [4, 3], 0), (REL, ORANGE, f"relative gate {REL:.1f}", [4, 3], 0),
                                  (INT, INK, f"integrated {INT:.1f} LUFS", None, -6),
                                  (ungated, DIM, f"without gates {ungated:.1f}", [1, 2], 6)):
        sx.line(X0, Y(v), X0 + W, Y(v), stroke=col, width=1.3 if dash is None else 1.0, dash=dash)
        sx.text(lab.replace("-", "−"), X0 + W + 8, Y(v) + dy, 11, col, valign="middle")
    for k, b in enumerate(blocks):
        t = 0.1 * k + 0.2                  # block k covers k·0.1 … k·0.1 + 0.4 s: drawn at its middle
        if not np.isfinite(b) or b <= ABS:
            sx.circle(X(t), Y(bot) - 3, 1.6, fill=FAINT, stroke=None)
        elif b <= REL:
            sx.circle(X(t), Y(b), 2.0, fill=ORANGE, stroke=None)
        else:
            sx.circle(X(t), Y(b), 2.0, fill=BLUE, stroke=None)
    yb = PY + PH + 8
    sx.line(X0, yb, X0 + W, yb, stroke=INK, width=0.9)
    for s_ in range(0, int(T) + 1):
        sx.line(X(s_), yb, X(s_), yb + 4, stroke=INK, width=0.9)
        sx.text(f"{s_} s", X(s_), yb + 17, 11, DIM, anchor="center")
    # a key
    ky = PY + PH + 46
    for i, (col, lab) in enumerate(((BLUE, f"counted ({counted})"), (ORANGE, "dropped by the relative gate"),
                                    (FAINT, "silence: dropped by the absolute gate"))):
        kx = X0 + [0, 130, 330][i]
        sx.circle(kx + 3, ky - 4, 2.5, fill=col, stroke=None)
        sx.text(lab, kx + 10, ky, 11, DIM)
