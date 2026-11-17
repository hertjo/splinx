import json
import os
import subprocess
import wave

import numpy as np
import scipy.io.wavfile
from scipy.signal import resample_poly
from splinx import draw as sx
from splinx.anim import speech
from splinx.client import find_cli

# Three sounds with the same sample peak, -1 dBFS, measured by the app's meter (splinx-cli audio loudness): a line of
# the neural voice, the same line squashed by hard saturation (every syllable pushed up to the peak), and the
# built-in tick effect repeated twice a second. Peak normalisation would leave them as they are; their loudness
# differs by up to 17 LU.
INK, DIM, FAINT, BLUE, ORANGE = "#16143C", "#6B6F86", "#C9CCDA", "#3B5BDB", "#E8590C"
R, PEAK = 48_000, 10 ** (-1 / 20)
cli = os.environ.get("SPLINX_CLI") or find_cli()
run = lambda *a: json.loads(subprocess.run([cli, "audio", *a], check=True, capture_output=True, text=True).stdout)

with wave.open(speech.speak("Take a single atom. It might decay in the next second, or wait for a thousand years.",
                            "am_onyx")) as f:
    voice = resample_poly(np.frombuffer(f.readframes(f.getnframes()), "<i2") / 32768, R // f.getframerate(), 1)
run("sfx", "tick", "tick.wav")
tick = scipy.io.wavfile.read("tick.wav")[1][:, 0].astype(float) / 32768
ticks = np.zeros(len(voice))
for k in range(0, len(voice) - len(tick), R // 2):
    ticks[k:k + len(tick)] += tick
squashed = np.tanh(8 * voice / np.abs(voice).max())
rows = []
for name, x in (("a line of narration", voice), ("the same line, squashed", squashed), ("a tick twice a second", ticks)):
    x = x / np.abs(x).max() * PEAK
    path = name.split()[1] + ".wav"
    scipy.io.wavfile.write(path, R, x.astype(np.float32))
    rows.append((name, x, run("loudness", path)))
    print(name, rows[-1][2])

X0, W, RH, GAP = 30, 520, 64, 30
T = len(voice) / R
with sx.doc("bg-lufs-vs-peak", X0 + W + 190, 30 + len(rows) * (RH + GAP)):
    for i, (name, x, m) in enumerate(rows):
        y0 = 30 + i * (RH + GAP)
        mid = y0 + RH / 2
        cols = 520
        edges = np.linspace(0, len(x), cols + 1).astype(int)
        for c in range(cols):
            seg = x[edges[c]:edges[c + 1]]
            cx = X0 + (c + 0.5) * W / cols
            sx.line(cx, mid - max(seg.max(), 0.002) * RH / 2, cx, mid - min(seg.min(), -0.002) * RH / 2,
                    stroke=BLUE, width=1.1)
        for s in (-1, 1):
            sx.line(X0, mid - s * PEAK * RH / 2, X0 + W, mid - s * PEAK * RH / 2, stroke=ORANGE, width=0.8, dash=[3, 2])
        sx.text(name, X0, y0 - 8, 12, INK)
        lufs = m["integrated"]
        sx.text(f"{lufs:.1f} LUFS".replace("-", "−"), X0 + W + 20, mid - 4, 15, INK, weight="bold")
        sx.text("peak −1.0 dBFS", X0 + W + 20, mid + 14, 11, ORANGE)
