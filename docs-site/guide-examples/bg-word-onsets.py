import wave

import numpy as np
from splinx import draw as sx
from splinx.anim import speech

# Where each word is heard. The neural voice's word times are where its model puts the phonemes; the loudness
# envelope (5 ms steps) rises a few hundredths of a second earlier. Onsets after a pause (dots) are paired with the
# nearest word; those near the line's median offset are taken, every other start moves by that median.
INK, DIM, FAINT, BLUE, WAVE = "#16143C", "#6B6F86", "#C9CCDA", "#3B5BDB", "#AEB6EE"
TEXT = "Pick a point on the curve. Then, slowly, drag it to the right."
path = speech.speak(TEXT, "af_sarah", 160, "kokoro")
ws = speech.words(path)
with wave.open(path) as f:
    rate = f.getframerate()
    x = np.frombuffer(f.readframes(f.getnframes()), "<i2").astype(float) / 32768
hop = round(speech.ONSET_HOP * rate)
onsets = speech._onsets(x, rate)
e = np.sqrt(np.mean(x[: len(x) // hop * hop].reshape(-1, hop) ** 2, axis=1))
level = speech.ONSET_LEVEL * e.max()
dur = len(x) / rate

X0, X1 = 110, 840
X = lambda t: X0 + (X1 - X0) * t / dur
with sx.doc("bg-word-onsets", 860, 300):
    yb, h = 170, 90                                     # the envelope's baseline and full height
    pts = [(X(j * speech.ONSET_HOP), yb - h * v / e.max()) for j, v in enumerate(e)]
    sx.poly([(X(0), yb)] + pts + [(pts[-1][0], yb)], fill=WAVE, stroke=None)
    sx.line(X0, yb - h * speech.ONSET_LEVEL, X1, yb - h * speech.ONSET_LEVEL, stroke=DIM, width=0.6, dash=[3, 3])
    sx.text("6 % of peak", X0 - 10, yb - h * speech.ONSET_LEVEL, 10.5, DIM, anchor="right", valign="middle")
    sx.text("loudness", X0 - 10, yb - h + 10, 11.5, INK, anchor="right", valign="middle")
    for t in onsets:
        sx.circle(X(t), yb - h * speech.ONSET_LEVEL, 2.6, fill=INK, stroke=None)
    for i, w in enumerate(ws):
        sx.line(X(w["model"]), yb + 8, X(w["model"]), yb + 24, stroke=FAINT, width=1.4)
        sx.line(X(w["start"]), yb + 30, X(w["start"]), yb + 46, stroke=BLUE, width=1.4)
        sx.text(w["text"].strip(".,"), X(w["start"]) + 2, 60 - 13 * (i % 2), 10.5, INK)
        sx.line(X(w["start"]), 64 - 13 * (i % 2), X(w["start"]), yb, stroke=FAINT, width=0.5)
    sx.text("model", X0 - 10, yb + 16, 11, DIM, anchor="right", valign="middle")
    sx.text("heard", X0 - 10, yb + 38, 11, BLUE, anchor="right", valign="middle")
    ya = 248
    sx.line(X0, ya, X1, ya, stroke=INK, width=0.9)
    for s in np.arange(0, dur + 1e-9, 0.5):
        sx.line(X(s), ya, X(s), ya + 4, stroke=INK, width=0.9)
        sx.text(f"{s:.1f} s", X(s), ya + 17, 10.5, DIM, anchor="center")
    shift = np.median([w["start"] - w["model"] for w in ws]) * 1000
    sx.text(f"median move {shift:.0f} ms", X0, 290, 11.5, BLUE)
