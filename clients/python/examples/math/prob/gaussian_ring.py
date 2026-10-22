"""A Gaussian mixture as a living density: the 8-Gaussian ring drawn as vector iso-bands (nested superlevel sets,
seam-free) with 3000 samples on top. The ring turns and breathes — every component widens and narrows again — and
the samples move with it coherently (each keeps its own standard normal draw), while the bands dim and brighten on
a fixed colour scale.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/prob/gaussian_ring.py
(writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

W, H = 480, 270
t = sm.math_theme()
P = sx.Plot(105, 0, 270, 270, (-3.2, 3.2), (-3.2, 3.2))

turn, std, shown = sx.Value(0.0), sx.Value(0.25), sx.Value(0.0)
z = sp.substream(1, "z").standard_normal((3000, 2))
k = sp.substream(1, "k").integers(0, 8, 3000)
vmax = float(sp.GMM.ring(8, 2.0, 0.25).pdf([2.0, 0.0]))  # the colour scale stays put


def ring():
    return sp.GMM.ring(8, 2.0, std(), phase=turn())


def bands():
    sp.density(P, ring(), levels=8, vmax=vmax)


def samples():
    if shown() > 0:
        sp.particles(P, ring().sample_with(z, k), r=0.9, color=t.lilac, opacity=85 * shown())


sx.background(t.bg)
sx.add(bands, samples)
sx.play(shown.to(1.0), duration=1.2)
sx.wait(0.4)
sx.play(turn.to(np.pi / 4), std.to(0.5), duration=3.0)
sx.play(turn.to(np.pi / 2), std.to(0.25), duration=3.0)
sx.wait(0.6)
sx.Anim("gaussian_ring", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline
