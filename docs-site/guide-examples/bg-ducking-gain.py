import json
import os
import subprocess
import wave

import numpy as np
from scipy.signal import resample_poly
from splinx import draw as sx
from splinx.anim import speech
from splinx.client import find_cli

# Ducking over real narration, computed by the app's own side-chain (splinx-cli audio duck, the default settings:
# depth 8 dB, attack 0.08 s, release 0.45 s, look-ahead 0.15 s, speech above -45 dBFS, pauses under 0.35 s held).
# Two lines of the neural voice with a 1.6 s pause between them. Top: the voice's level every 10 ms and where it
# counts as speech. Bottom: the gain the music gets, which starts down before each line and comes back up slowly.
INK, DIM, FAINT, BLUE, ORANGE = "#16143C", "#6B6F86", "#C9CCDA", "#3B5BDB", "#E8590C"
R = 48_000
cli = os.environ.get("SPLINX_CLI") or find_cli()


def say(text):
    with wave.open(speech.speak(text, "am_onyx")) as f:
        return resample_poly(np.frombuffer(f.readframes(f.getnframes()), "<i2") / 32768, R // f.getframerate(), 1)


x = np.concatenate([np.zeros(int(0.8 * R)), say("Take a single atom."), np.zeros(int(1.6 * R)),
                    say("It might decay in the next second."), np.zeros(int(1.0 * R))])
with wave.open("voice.wav", "wb") as f:
    f.setnchannels(1), f.setsampwidth(2), f.setframerate(R)
    f.writeframes((np.clip(x, -1, 1) * 32767).astype("<i2").tobytes())
d = json.loads(subprocess.run([cli, "audio", "duck", "voice.wav"], check=True, capture_output=True, text=True).stdout)
level, on, gain = np.array(d["level"]), np.array(d["speech"]), np.array(d["gain"])
n = len(level)
T = n * 0.01
starts = [k for k in range(n) if on[k] and (k == 0 or not on[k - 1])]
ends = [k for k in range(n) if on[k] and (k == n - 1 or not on[k + 1])]
k0 = starts[1]                                           # the second line's first step
down = next(k for k in range(k0 - 40, k0) if gain[k] < gain[k - 1] - 0.01)
print("speech spans", [(a / 100, (b + 1) / 100) for a, b in zip(starts, ends)], "gain leaves 0 at", down / 100)

X0, W = 70, 600
X = lambda t: X0 + W * t / T
LY, LH = 40, 130
GY, GH = 230, 110
Yl = lambda v: LY + LH * (0 - np.clip(v, -80, 0)) / 80
Yg = lambda v: GY + GH * (2 - np.clip(v, -10, 2)) / 12
with sx.doc("bg-ducking-gain", X0 + W + 30, GY + GH + 50):
    # speech, shaded through both panels
    for a, b in zip(starts, ends):
        for y0, h in ((LY, LH), (GY, GH)):
            sx.rect(X(a / 100), y0, X((b + 1) / 100) - X(a / 100), h, fill="#EEF1FB", stroke=None)
    sx.text("the voice's level every 10 ms; shaded: speech (short pauses held)", X0, LY - 10, 12, INK)
    for v in (0, -20, -40, -60, -80):
        sx.line(X0, Yl(v), X0 + W, Yl(v), stroke=FAINT, width=0.5)
        sx.text(f"{v}".replace("-", "−"), X0 - 8, Yl(v), 10.5, DIM, anchor="right", valign="middle")
    sx.text("dBFS", X0 - 8, LY - 14, 10.5, DIM, anchor="right")
    sx.line(X0, Yl(-45), X0 + W, Yl(-45), stroke=ORANGE, width=0.9, dash=[4, 3])
    sx.text("speech above −45", X(starts[1] / 100) - 30, Yl(-45) + 13, 11, ORANGE, anchor="right")
    sx.polyline(np.c_[X0 + W * (np.arange(n) + 0.5) / n, Yl(level)], stroke=BLUE, width=1.0)
    # the gain
    sx.text("the music's gain", X0, GY - 10, 12, INK)
    for v in (0, -4, -8):
        sx.line(X0, Yg(v), X0 + W, Yg(v), stroke=FAINT if v else DIM, width=0.5 if v else 0.8)
        sx.text(f"{v}".replace("-", "−") if v else "0", X0 - 8, Yg(v), 10.5, DIM, anchor="right", valign="middle")
    sx.text("dB", X0 - 8, GY - 14, 10.5, DIM, anchor="right")
    sx.polyline(np.c_[X0 + W * (np.arange(n) + 0.5) / n, Yg(gain)], stroke=ORANGE, width=1.8)
    # the look-ahead at the second line
    ya = Yg(1.2)
    sx.line(X(down / 100), ya, X(k0 / 100), ya, stroke=INK, width=0.9)
    for t in (down / 100, k0 / 100):
        sx.line(X(t), ya - 3, X(t), ya + 3, stroke=INK, width=0.9)
    sx.text(f"starts {(k0 - down) / 100:.2f} s early", X(down / 100) - 6, ya, 11, INK, anchor="right", valign="middle")
    # the release after the first line
    e = (ends[0] + 1) / 100
    sx.text("back up slowly", X(e) + 22, Yg(-5), 11, INK, valign="middle")
    yb = GY + GH + 10
    sx.line(X0, yb, X0 + W, yb, stroke=INK, width=0.9)
    for s in range(0, int(T) + 1):
        sx.line(X(s), yb, X(s), yb + 4, stroke=INK, width=0.9)
        sx.text(f"{s} s", X(s), yb + 17, 11, DIM, anchor="center")
