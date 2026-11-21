import os
import tempfile

import numpy as np
from splinx import draw as sx
from splinx.anim import frames, keys, markers

# Three sound effects mixed by the engine (anim.soundtrack), the levels it keeps for amp() (anim.audioEnvelope),
# read through expressions on a hidden probe, and a circle whose scale follows them; every curve from the engine.
INK, DIM, FAINT, BLUE, GREY = "#16143C", "#6B6F86", "#C9CCDA", "#4757D6", "#A9ABBC"
T = 3.0


def left(path):
    raw = open(path, "rb").read()
    return np.frombuffer(raw[raw.index(b"data") + 8:], "<f4")[::2].astype(float)


with sx.doc("bg-sound-levels", 760, 420):
    keys.settings(duration=T, fps=30)
    for sound, t in (("whoosh", 0.3), ("impact", 1.2), ("chime", 2.0)):
        markers.sound(sound, t=t)
    wav = os.path.join(tempfile.mkdtemp(), "mix.wav")
    frames.soundtrack(wav)
    keys.audio_envelope()
    probe = sx.circle(-500, -500, 2, fill=None, stroke=None)
    keys.expression(probe, "x", "amp()")
    keys.expression(probe, "y", "amp('sound', 0.1)")
    dot = sx.circle(-400, -500, 10, fill=None, stroke=None)
    keys.expression(dot, "scale", "1 + 0.6 * amp('sound', 0.1)")
    ts = np.linspace(0, T, 361)
    raw = [keys.value_at(probe, "x", t) for t in ts]
    smooth = [keys.value_at(probe, "y", t) for t in ts]
    scale = [keys.value_at(dot, "scale", t) for t in ts]
    x = left(wav)

    X0, X1 = 110, 730
    X = lambda s: X0 + (X1 - X0) * s / T
    # the waveform, its peak every 10 ms
    MID, HALF = 60, 34
    peaks = np.abs(x[: len(x) // 480 * 480]).reshape(-1, 480).max(1)
    top = peaks.max()
    for k, p in enumerate(peaks):
        h = max(HALF * p / top, 0.4)
        sx.line(X((k + 0.5) / 100), MID - h, X((k + 0.5) / 100), MID + h, stroke=GREY, width=(X1 - X0) / len(peaks) * 1.02)
    sx.text("sound", X0 - 12, MID + 4, 10, DIM, anchor="right")
    for sound, t in (("whoosh", 0.3), ("impact", 1.2), ("chime", 2.0)):
        sx.text(sound, X(t) + 4, MID - HALF - 6, 9, DIM)
    # the levels
    LY, LH = 120, 110
    sx.line(X0, LY + LH, X1, LY + LH, stroke=FAINT, width=0.8)
    sx.polyline([(X(t), LY + LH - LH * v) for t, v in zip(ts, raw)], stroke=GREY, width=1.1)
    sx.polyline([(X(t), LY + LH - LH * v) for t, v in zip(ts, smooth)], stroke=BLUE, width=1.6)
    sx.text("amp()", X0 - 12, LY + 30, 10, DIM, anchor="right")
    sx.text("amp('sound', 0.1)", X0 - 12, LY + 46, 10, BLUE, anchor="right")
    for v in (0, 1):
        sx.text(f"{v}", X0 - 4, LY + LH - LH * v + 3, 8, DIM, anchor="right")
    # the scale it drives
    SY, SH = 270, 80
    sx.line(X0, SY + SH, X1, SY + SH, stroke=FAINT, width=0.8)
    sx.polyline([(X(t), SY + SH - SH * (s - 1) / 0.6) for t, s in zip(ts, scale)], stroke=INK, width=1.4)
    sx.text("scale", X0 - 12, SY + SH / 2 + 4, 10, DIM, anchor="right")
    for v in (1.0, 1.6):
        sx.text(f"{v:.1f}", X0 - 4, SY + SH - SH * (v - 1) / 0.6 + 3, 8, DIM, anchor="right")
    AY = 385
    sx.line(X0, AY, X1, AY, stroke=FAINT, width=0.8)
    for s in np.arange(0, T + 1e-9, 0.5):
        sx.line(X(s), AY, X(s), AY + 4, stroke=DIM, width=0.7)
        sx.text(f"{s:.1f} s", X(s), AY + 17, 9, DIM, anchor="center")
