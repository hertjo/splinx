"""Series, seen. Left: 1/2 + 1/4 + 1/8 + … fills the square, each piece half of what is left. Right: the partial sums
hop along number lines — the geometric series creeping up to 1, the alternating harmonic series swinging back and
forth (sky forwards, violet back) round ln 2, ever closer. Then 1/4 + 1/16 + … as three colours sharing the square:
each gets a third.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/series_sums.py (writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx
import splinx.math as sm

W, H = 480, 270
t = sm.math_theme()
L1 = sx.NumberLine(250, 92, 210, (0, 1.0), step=0.25, col=t.soft, size=8)
L2 = sx.NumberLine(250, 206, 210, (0, 1.0), step=0.25, col=t.soft, size=8)
geo = sm.PartialSums(L1, lambda k: 0.5 ** k, limit=1)
alt = sm.PartialSums(L2, lambda k: (-1) ** (k + 1) / k, limit=np.log(2), limit_label=r"$\ln 2$")
half = sm.GeometricSquares(24, 30, 190, ratio=0.5)
quarter = sm.GeometricSquares(24, 30, 190, ratio=0.25)

sx.background(t.bg)
sx.add(half, geo, alt)
sx.wait(0.5)
sx.play(half.to(9), geo.to(9), alt.to(9), duration=6.0, ease="linear")
sx.play(alt.to(40), duration=3.0)
sx.wait(0.6)
sx.play(sx.FadeOut(half), duration=0.5)
sx.add(quarter)
sx.play(quarter.to(5), duration=3.0, ease="linear")
sx.wait(1.2)
sx.Anim("series_sums", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline
