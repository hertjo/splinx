import os
import tempfile

import numpy as np
from splinx import draw as sx
from splinx.anim import frames, keys
from splinx.draw import session

# The sound anim.export puts under a video, as the engine writes it (anim.soundtrack): three of the built-in effects
# placed at 0.30 s, 1.00 s and 1.40 s, mixed at 48 kHz, brought to the loudness target and kept under the ceiling.
# The video runs at 30 fps, so one frame is 1,600 samples and an effect starts on the sample of its time.
INK, DIM, FAINT, BLUE, ORANGE = "#16143C", "#6B6F86", "#C9CCDA", "#4757D6", "#C4701F"
RATE, FPS, T = 48_000, 30, 2.4
CUES = [("whoosh", 0.30), ("click", 1.00), ("chime", 1.40)]


def read_wav_f32(path):
    """A 32-bit float stereo WAV as (rate, left channel)."""
    b = open(path, "rb").read()
    i, rate = 12, RATE
    while i < len(b):
        cid, size = b[i:i + 4], int.from_bytes(b[i + 4:i + 8], "little")
        if cid == b"fmt ":
            rate = int.from_bytes(b[i + 12:i + 16], "little")
        if cid == b"data":
            x = np.frombuffer(b[i + 8:i + 8 + size], "<f4").reshape(-1, 2)
            return rate, x[:, 0].astype(float)
        i += 8 + size + (size & 1)
    raise ValueError("no data chunk")


with sx.doc("bg-export-soundtrack", 760, 500):
    # the document whose sound is written: a 2.4 s animation with three effects
    dot = sx.circle(-40, -40, 1, fill=None, stroke=None)
    keys.key(dot, "x", 0, 0)
    keys.settings(duration=T, fps=FPS)
    ids = {name: session().ex("narration.effect.add", sound=f"builtin:{name}", start=t)["id"] for name, t in CUES}
    tmp = tempfile.mkdtemp()
    report = frames.soundtrack(os.path.join(tmp, "mix.wav"))
    rate, x = read_wav_f32(os.path.join(tmp, "mix.wav"))
    # the click on its own: the same document with the other two effects taken out
    for name in ("whoosh", "chime"):
        session().ex("narration.effect.remove", id=ids[name])
    frames.soundtrack(os.path.join(tmp, "click.wav"))
    _, click = read_wav_f32(os.path.join(tmp, "click.wav"))
    assert rate == RATE and len(x) == int(T * RATE), (rate, len(x))

    # ---- a: the whole soundtrack, its peak every 10 ms, with the effects' places and the video's frames ----
    sx.text("a", 20, 26, 14, INK, weight="bold")
    X0, X1, MID, HALF = 70, 730, 120, 62
    X = lambda s: X0 + (X1 - X0) * s / T
    step = RATE // 100
    peaks = np.abs(x[: len(x) // step * step]).reshape(-1, step).max(1)
    top = peaks.max()
    for k, p in enumerate(peaks):
        h = max(HALF * (p / top) ** 0.6, 0.4)
        cx = X((k + 0.5) / 100)
        sx.line(cx, MID - h, cx, MID + h, stroke=BLUE, width=(X1 - X0) / len(peaks) * 1.02)
    for name, t in CUES:
        sx.line(X(t), MID - HALF - 14, X(t), MID + HALF + 4, stroke=ORANGE, width=1.0, dash=[3, 2])
        sx.text(f"{name} {t:.2f} s", X(t) + 4, MID - HALF - 14, 10, ORANGE, valign="middle")
    # the frames along the foot: a tick per frame, labelled each half second
    FY = MID + HALF + 22
    sx.line(X0, FY, X1, FY, stroke=FAINT, width=0.8)
    for f in range(int(T * FPS) + 1):
        major = f % 15 == 0
        sx.line(X(f / FPS), FY, X(f / FPS), FY + (6 if major else 3), stroke=DIM if major else FAINT, width=0.7)
        if major:
            sx.text(f"{f / FPS:.1f} s", X(f / FPS), FY + 18, 9, DIM, anchor="center")
    sx.text("frames at 30 fps", X0, FY - 8, 9, DIM)
    loud = report["loudness"]
    sx.text(f"{report['effects']} effects · {loud:.1f} LUFS · peak {report['peak']:.1f} dBFS", X1, 26, 10, DIM, anchor="right")

    # ---- b: 30 ms around the click: the samples, and frame 30 starting at sample 48,000 ----
    sx.text("b", 20, 270, 14, INK, weight="bold")
    a0, a1 = int(0.990 * RATE), int(1.020 * RATE)
    seg = x[a0:a1]
    BX0, BX1, BMID, BH = 70, 730, 370, 66
    BX = lambda n: BX0 + (BX1 - BX0) * (n - a0) / (a1 - a0)
    cseg = click[a0:a1]
    lim = max(np.abs(cseg).max(), 1e-9)
    sx.line(BX0, BMID, BX1, BMID, stroke=FAINT, width=0.7)
    sx.polyline([(BX(a0 + i), BMID - BH * v / lim) for i, v in enumerate(cseg)], stroke=BLUE, width=0.9)
    sx.line(BX(48_000), BMID - BH - 18, BX(48_000), BMID + BH + 6, stroke=INK, width=1.0, dash=[3, 2])
    first = a0 + int(np.argmax(np.abs(cseg) > 0))
    sx.dot(BX(first), BMID, 3.2, col=ORANGE)
    sx.text(f"the click's first sample: {first:,}", BX(first) + 8, BMID + BH + 22, 10, ORANGE)
    sx.text("frame 30 begins: sample 48,000 = 1.000 s × 48 kHz", BX(48_000) - 6, BMID - BH - 18, 10, INK, anchor="right", valign="middle")
    for ms in (990, 1000, 1010, 1020):
        n = ms * RATE // 1000
        sx.text(f"{ms} ms", BX(n), BMID + BH + 44, 9, DIM, anchor="center")
