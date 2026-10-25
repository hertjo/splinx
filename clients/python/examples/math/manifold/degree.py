"""Counting with signs. Below, a bump form ω near q on the circle; above, its pullback under a map of degree 1
with a fold: three bumps, two blue (f preserves orientation there) and one purple (it reverses it). As q moves
past the fold two of them merge and vanish together; the signed total stays deg f · ∫ω.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/manifold/degree.py
(writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

W, H = 480, 270
t = sm.math_theme()
f = lambda th: th + 1.6 * np.sin(th)  # noqa: E731
sp = mf.SignedPreimages(240, 135, 52, f, q=np.pi + 0.3, horizontal=True, gap=230)
readout = lambda: sx.tex(rf"$\int f^*\omega = {sp.signed_integral():.3f},\ \int\omega = {sp.integral():.3f}$",  # noqa: E731
                         240, 255, 10, t.ink, "center")

sx.background(t.bg)
sx.add(sp, readout)
sx.play(sp.pull(1), duration=2.0, ease="in_out")
sx.play(sp.move(np.pi + 2.2), duration=4.0, ease="in_out")
sx.play(sp.move(np.pi - 1.2), duration=4.0, ease="in_out")
sx.wait(0.5)
sx.Anim("degree", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline
