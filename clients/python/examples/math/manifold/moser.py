"""Moser's trick on the flat torus: an uneven area form f dx∧dy (shaded) with the same total area as dx∧dy.
A grid of equal squares flows along Moser's vector field X_t = −∇φ / ((1 − t) + t f) and ends crowded where f is
large: every image cell then holds the same f-mass. The torus wraps: cells leaving one side come back on the other.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/manifold/moser.py
(writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

W, H = 480, 270
t = sm.math_theme()
f = lambda x, y: 1 + 0.7 * np.exp(-((x - .3) ** 2 + (y - .6) ** 2) / .02) + 0.5 * np.exp(-((x - .7) ** 2 + (y - .3) ** 2) / .03)  # noqa: E731
m = mf.MoserFlow(f, n=64)
view = mf.MoserView(sx.Plot(110, 10, 250, 250, (0, 1), (0, 1)), m, k=12)

sx.background(t.bg)
sx.add(view)
sx.wait(0.5)
sx.play(view.run(1.0), duration=5.0)
sx.wait(0.5)
sx.play(view.run(0.0), duration=3.0)
sx.Anim("moser", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline
