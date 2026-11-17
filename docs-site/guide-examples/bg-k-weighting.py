import json
import math
import os
import subprocess

from splinx import draw as sx
from splinx.client import find_cli

# The K-weighting filter of BS.1770, as the app's loudness meter runs it (splinx-cli audio kweight: the response of
# its two biquads at 48 kHz): a high shelf of about +4 dB above 1.5 kHz, for the head's effect on sound reaching
# the ear, and a high-pass near 38 Hz, for the ear's weak response to the lowest notes.
INK, DIM, FAINT, BLUE, ORANGE = "#16143C", "#6B6F86", "#C9CCDA", "#3B5BDB", "#E8590C"
cli = os.environ.get("SPLINX_CLI") or find_cli()
resp = json.loads(subprocess.run([cli, "audio", "kweight"], check=True, capture_output=True, text=True).stdout)["response"]
at = lambda f: min(resp, key=lambda p: abs(math.log(p[0] / f)))[1]

X0, W, Y0, H = 70, 560, 30, 200
F0, F1, D0, D1 = 10.0, 20_000.0, -24.0, 6.0
X = lambda f: X0 + W * math.log(f / F0) / math.log(F1 / F0)
Y = lambda d: Y0 + H * (D1 - max(D0, min(D1, d))) / (D1 - D0)
with sx.doc("bg-k-weighting", X0 + W + 30, Y0 + H + 50):
    for d in (-24, -18, -12, -6, 0, 6):
        sx.line(X0, Y(d), X0 + W, Y(d), stroke=FAINT if d else DIM, width=0.5 if d else 0.8)
        sx.text(f"{d:+d}".replace("-", "−") if d else "0", X0 - 8, Y(d), 10.5, DIM, anchor="right", valign="middle")
    sx.text("dB", X0 - 8, Y0 - 12, 10.5, DIM, anchor="right")
    for f, lab in ((20, "20"), (50, "50"), (100, "100"), (200, "200"), (500, "500"), (1000, "1k"), (2000, "2k"),
                   (5000, "5k"), (10000, "10k"), (20000, "20k")):
        sx.line(X(f), Y0 + H, X(f), Y0 + H + 4, stroke=INK, width=0.8)
        sx.text(lab, X(f), Y0 + H + 17, 10.5, DIM, anchor="center")
    sx.text("frequency (Hz)", X0 + W / 2, Y0 + H + 36, 11, DIM, anchor="center")
    sx.line(X0, Y0 + H, X0 + W, Y0 + H, stroke=INK, width=0.9)
    sx.polyline([(X(f), Y(d)) for f, d in resp if F0 <= f <= F1], stroke=BLUE, width=1.8)
    hi, lo, k, lo20 = at(10_000), at(38), at(1000), at(20)
    m = lambda d: f"{d:+.1f}".replace("-", "−")
    sx.text(f"high shelf: {m(hi)} dB at 10 kHz", X(19_000), Y(-3), 11.5, BLUE, anchor="right", valign="middle")
    sx.circle(X(1000), Y(k), 3, fill=INK, stroke=None)
    sx.text(f"1 kHz: {m(k)} dB", X(1000), Y(-3), 11, INK, anchor="center", valign="middle")
    sx.circle(X(38), Y(lo), 3, fill=ORANGE, stroke=None)
    sx.text(f"high-pass, 38 Hz: {m(lo)} dB", X(38) + 8, Y(-9), 11, ORANGE, valign="middle")
    sx.circle(X(20), Y(lo20), 3, fill=DIM, stroke=None)
    sx.text(f"20 Hz: {m(lo20)} dB", X(20) + 8, Y(-15), 11, DIM, valign="middle")
