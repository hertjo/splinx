"""One function two ways: a raster (left, smooth, cheap every frame) and crisp vector phase sectors (right, nested
wedges, seam-free, for stills and PDFs); then the phase net (isochromatic rays
and modulus circles, crossing at right angles) grows over the raster.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/domain_vector.py (writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx
import splinx.math as sm

W, H = 480, 270
t = sm.math_theme()
P1 = sx.Plot(12, 30, 222, 200, (-1.65, 1.65), (-1.5, 1.5))
P2 = sx.Plot(246, 30, 222, 200, (-1.65, 1.65), (-1.5, 1.5))


def f(z):
    return (z - 0.7) * (z + 0.6 - 0.3j) ** 2 / (z - 0.2 - 0.9j)


net = sx.Value(0.0)


def scene():
    sm.domain_color(P1, f)
    sm.domain_color(P2, f, mode="vector", n=16)
    if net() > 0.01:
        sm.phase_net(P1, f, n=16, color=t.ink, opacity=60 * net(), width=0.6)
    sx.text("raster", P1.x0 + P1.w / 2, 252, 10, t.soft, anchor="center")
    sx.text("vector", P2.x0 + P2.w / 2, 252, 10, t.soft, anchor="center")


sx.background(t.bg)
sx.add(scene)
sx.wait(1.5)
sx.play(net.to(1.0), duration=1.5)
sx.wait(2.0)
sx.Anim("domain_vector", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline
