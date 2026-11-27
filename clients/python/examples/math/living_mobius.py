"""A Möbius map, native and keyable: the domain colouring of f(z) = (z − a)/(1 − conj(a) z), a disc automorphism, with
its zero and pole marked, and a grid pushed through the same map beside it. The parameter a travels once round a
circle on the Timeline (two keyed numbers, a and aIm, driven by expressions), so the zero inside the unit disc and the
pole outside it move together and the grid flows with them. Nothing is redrawn by Python: the document's live effects
recolour and reshape every frame, in the app and in the exported video.

Run from the app's Script panel to watch it on the Timeline, or: python examples/math/living_mobius.py (writes
figs/living_mobius.mp4).
"""
import os

from splinx import draw as sx
import splinx.math as sm

W, H = 960, 480
F = "(z - a) / (1 - conj(a) * z)"

with sx.doc("living_mobius", W, H):
    sx.background("#08072A")
    left = sx.Plot(40, 40, 400, 400, (-2, 2), (-2, 2))
    right = sx.Plot(520, 40, 400, 400, (-2, 2), (-2, 2))
    d = sm.live_domain(left, F, a=0.5, marks=True, phase_lines=6)
    g = sm.conformal_grid(right, F, a=0.5, step=0.25, minor=1)
    for obj in (d, g):
        obj.expression("a", "0.5 * cos(tau * t / 6)")
        obj.expression("a_im", "0.5 * sin(tau * t / 6)")
    sx.circle(240, 240, 100, fill=None, stroke="#ECE9FF", width=1.2)   # the unit circle, which the map keeps
    s = sx.session()
    s.ex("anim.settings", duration=6, fps=30)
    os.makedirs(sx.OUT, exist_ok=True)
    s.ex("anim.export", path=os.path.join(sx.OUT, "living_mobius.mp4"), scale=1)
