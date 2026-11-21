import os
import tempfile

import numpy as np
from splinx import draw as sx
from splinx.anim import frames, keys, markers
from splinx.draw import session

# A ball that falls 0.6 s after the marker "drop", an impact tied to the marker 0.6 s after it (anim.sound) and a
# chime placed at a fixed 2.6 s. The marker is then moved from 1.0 s to 1.6 s. Both panels are the engine's own
# numbers: the ball's height from anim.valueAt, the sound from anim.soundtrack.
INK, DIM, FAINT, BLUE, ORANGE = "#16143C", "#6B6F86", "#C9CCDA", "#4757D6", "#C4701F"
RATE, T = 48_000, 3.6


def left(path):
    raw = open(path, "rb").read()
    return np.frombuffer(raw[raw.index(b"data") + 8:], "<f4")[::2].astype(float)


with sx.doc("bg-sound-cue", 760, 430):
    ball = sx.circle(-50, -50, 2, fill=None, stroke=None)
    keys.expression(ball, "y", "140 * smoothstep(0, 0.6, since('drop')) ** 2")
    keys.settings(duration=T, fps=30)
    markers.set("drop", 1.0)
    markers.sound("impact", at="drop", offset=0.6)
    markers.sound("chime", t=2.6, db=-8)
    tmp = tempfile.mkdtemp()
    runs = []
    for drop in (1.0, 1.6):
        markers.set("drop", drop)
        frames.soundtrack(os.path.join(tmp, f"{drop}.wav"))
        ys = [session().ex("anim.valueAt", id=ball.id, prop="y", t=t) for t in np.linspace(0, T, 181)]
        runs.append((drop, left(os.path.join(tmp, f"{drop}.wav")), ys))
    top = max(np.abs(x).max() for _, x, _ in runs)

    X0, X1 = 80, 730
    X = lambda s: X0 + (X1 - X0) * s / T
    for i, (drop, x, ys) in enumerate(runs):
        y0 = 40 + 180 * i
        sx.text("ab"[i], 20, y0 + 4, 14, INK, weight="bold")
        # the ball's height (falling is down), above the sound
        HY, HH = y0 + 14, 46
        pts = [(X(t), HY + HH * y / 140) for t, y in zip(np.linspace(0, T, 181), ys)]
        sx.polyline(pts, stroke=INK, width=1.3)
        sx.text("ball", X0 - 10, HY + 4, 10, DIM, anchor="right")
        # the sound, its peak every 10 ms
        MID, HALF = y0 + 112, 32
        peaks = np.abs(x[: len(x) // 480 * 480]).reshape(-1, 480).max(1)
        for k, p in enumerate(peaks):
            h = max(HALF * (p / top) ** 0.6, 0.4)
            sx.line(X((k + 0.5) / 100), MID - h, X((k + 0.5) / 100), MID + h, stroke=BLUE, width=(X1 - X0) / len(peaks) * 1.02)
        sx.text("sound", X0 - 10, MID + 4, 10, DIM, anchor="right")
        # the marker, and the two sounds' places
        sx.line(X(drop), y0 - 6, X(drop), MID + HALF + 4, stroke=ORANGE, width=1.2)
        sx.text(f"drop {drop:.1f} s", X(drop) + 5, y0 - 6, 10, ORANGE, valign="middle")
        land = drop + 0.6
        sx.line(X(land), HY + HH + 2, X(land), MID - HALF - 2, stroke=ORANGE, width=0.9, dash=[3, 2])
        sx.text(f"impact = drop + 0.6 s", X(land) + 5, MID - HALF - 6, 9, ORANGE)
        sx.text("chime at 2.6 s (fixed)", X(2.6) + 5, MID + HALF + 14, 9, DIM)
    # time axis
    AY = 395
    sx.line(X0, AY, X1, AY, stroke=FAINT, width=0.8)
    for s in np.arange(0, T + 1e-9, 0.5):
        sx.line(X(s), AY, X(s), AY + 5, stroke=DIM, width=0.7)
        sx.text(f"{s:.1f} s", X(s), AY + 18, 9, DIM, anchor="center")
