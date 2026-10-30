"""Times-table circles: 240 points on a circle, each joined to k times itself modulo 240. As k sweeps from 2 to 10 the
chords' envelope is a cardioid (k = 2), a nephroid (k = 3), then flowers with k − 1 petals.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/times_table.py (writes figs/*.mp4).
"""
import numpy as np
from splinx import draw as sx
import splinx.math as sm

W, H = 960, 540
t = sm.math_theme()
N, R, C = 240, 230, np.array([600.0, 270.0])
k = sx.Value(2.0)
lut = sm.phase_colors(np.linspace(0, 2 * np.pi, 8, endpoint=False))   # 8 colour groups around the loop
NAMES = {2: "cardioid", 3: "nephroid", 4: "three petals", 5: "four petals"}


def chords():
    seg = sm.times_table(N, k()) * [R, -R] + C
    for g in range(8):
        part = seg[g::8]
        sx.multi([p for p in part], stroke=lut[g], width=0.7, fill=None, opacity=80, glow={"size": 3, "opacity": 45})
    sx.circle(*C, R, fill=None, stroke=t.ghost, width=1.0)


def caption():
    sx.tex(r"$i \;\mapsto\; k\,i \bmod 240$", 50, 110, 26, t.ink)
    sx.text(f"k = {k():.2f}", 52, 160, 22, t.lilac)
    near = round(k())
    if abs(k() - near) < 0.06 and near in NAMES:
        sx.text(NAMES[near], 52, 196, 18, t.sky)


sx.background(t.bg)
sx.add(chords, caption)
for target in (3, 4, 5, 10):
    sx.play(k.to(float(target)), duration=3.0 if target < 10 else 7.0, ease="smooth")
    sx.wait(0.6)
sx.Anim("times_table", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
