import json
import os
import subprocess
import wave

import numpy as np
from splinx import draw as sx
from splinx.anim import speech
from splinx.client import find_cli
from splinx.plaintext import textw

# Forced alignment with a reference, computed with splinx-cli align (the app's aligner). The line is read by one
# neural voice (the reference, word times exact) and by another standing in for a recording, whose own exact
# times are the truth to measure against. With --reference the recording's words are found by dynamic time warping
# of the two readings' log-mel spectra; without it, from the recording's loudness and the words' expected lengths.
INK, DIM, FAINT, BLUE, ORANGE, WAVE = "#16143C", "#6B6F86", "#C9CCDA", "#3B5BDB", "#E8590C", "#AEB6EE"
TEXT = "Five and seven do the same. Every prime removes its multiples, until only the one is left."
ref = speech.speak(TEXT, "af_heart", None, "kokoro")
rec = speech.speak(TEXT, "bm_george", None, "kokoro")
ref_w, truth = speech.words(ref), speech.words(rec)
cli = os.environ.get("SPLINX_CLI") or find_cli()


def align(*extra):
    out = subprocess.run([cli, "align", rec, "--text", TEXT, *extra], capture_output=True, text=True, check=True)
    return json.loads(out.stdout)["words"]


dtw, energy = align("--reference", ref), align()


def errors(found):
    e = [abs(a[k] - b[k]) * 1000 for a, b in zip(found, truth) for k in ("start", "end")]
    return np.mean(e), np.median(e)


def samples(path):
    with wave.open(path) as f:
        return np.frombuffer(f.readframes(f.getnframes()), "<i2").astype(float) / 32768, f.getframerate()


X0 = 120
U = (860 - X0 - 24) / max(samples(ref)[0].size / samples(ref)[1], samples(rec)[0].size / samples(rec)[1])  # pt a second
X = lambda t: X0 + U * t


def strip(path, y, h):
    x, rate = samples(path)
    cols = int(len(x) / rate * U / 1.5)
    peak = np.abs(x).max()
    for c in range(cols):
        a, b = int(c * len(x) / cols), int((c + 1) * len(x) / cols)
        v = (np.abs(x[a:b]).max() / peak) ** 0.6 * h / 2
        cx = X((a + b) / 2 / rate)
        sx.line(cx, y - v, cx, y + v, stroke=WAVE, width=1.0)
    return len(x) / rate


with sx.doc("bg-align-reference", 860, 350):
    yr, yc = 100, 230
    dr = strip(ref, yr, 52)
    dc = strip(rec, yc, 52)
    sx.text("reference", X0 - 12, yr - 6, 12, INK, anchor="right", valign="middle")
    sx.text("neural voice", X0 - 12, yr + 10, 11, DIM, anchor="right", valign="middle")
    sx.text("recording", X0 - 12, yc - 6, 12, INK, anchor="right", valign="middle")
    sx.text("another voice", X0 - 12, yc + 10, 11, DIM, anchor="right", valign="middle")
    # each word's label row (0 the top, 2 next to the wave): above every later word whose leader runs through the label
    rows = [0] * len(ref_w)
    for i in range(len(ref_w) - 1, -1, -1):
        x0 = X(ref_w[i]["start"])
        x1 = x0 + 2 + textw(ref_w[i]["text"].strip(".,"), 10.5) + 2
        under = [rows[j] for j in range(i + 1, len(ref_w)) if X(ref_w[j]["start"]) <= x1]
        rows[i] = min([2] + [r - 1 for r in under])
        assert rows[i] >= 0, ref_w[i]["text"]
    for i, w in enumerate(ref_w):
        sx.line(X(w["start"]), yr - 30, X(w["start"]), yr + 30, stroke=INK, width=0.8)
        sx.line(X(w["start"]), yr - 30, X(w["start"]), yr - (60 - 13 * rows[i]), stroke=FAINT, width=0.8)
        sx.text(w["text"].strip(".,"), X(w["start"]) + 2, yr - (62 - 13 * rows[i]), 10.5, INK)
        # the boundary carried along the warping path
        sx.line(X(w["start"]), yr + 30, X(dtw[i]["start"]), yc - 30, stroke=FAINT, width=0.8)
    for i in range(len(truth)):
        sx.line(X(dtw[i]["start"]), yc - 30, X(dtw[i]["start"]), yc + 30, stroke=BLUE, width=1.1)
        sx.line(X(truth[i]["start"]), yc + 30, X(truth[i]["start"]), yc + 38, stroke=INK, width=1.1)
        sx.line(X(energy[i]["start"]), yc + 44, X(energy[i]["start"]), yc + 52, stroke=ORANGE, width=1.1)
    sx.text("true start", X0 - 12, yc + 34, 10.5, INK, anchor="right", valign="middle")
    sx.text("loudness only", X0 - 12, yc + 48, 10.5, ORANGE, anchor="right", valign="middle")
    yb = 302
    sx.line(X0, yb, X(max(dr, dc)), yb, stroke=INK, width=0.9)
    for s in range(0, int(max(dr, dc)) + 1):
        sx.line(X(s), yb, X(s), yb + 4, stroke=INK, width=0.9)
        sx.text(f"{s} s", X(s), yb + 17, 11, DIM, anchor="center")
    m1, d1 = errors(dtw)
    m2, d2 = errors(energy)
    sx.text(f"word edges off by: with the reference {m1:.0f} ms mean, {d1:.0f} ms median", X0, 340, 11.5, BLUE)
    sx.text(f"loudness only {m2:.0f} ms mean, {d2:.0f} ms median", X0 + 440, 340, 11.5, ORANGE)
