"""Factorisations told geometrically: A = P D P⁻¹ (to the eigenbasis, stretch along the axes, back) and
A = U Σ Vᵀ (rotate, stretch, rotate: the unit circle becomes the ellipse with semi-axes σ₁, σ₂), each factor lit
while it acts on the plane.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/factorizations.py (writes figs/*.mp4).
"""
from splinx import draw as sx
import splinx.math as sm

W, H = 480, 270
t = sm.math_theme()
P = sx.Plot(0, 0, W, H, (-4.8, 4.8), (-2.7, 2.7))
L = sm.LinearMap(P, det=False, labels=False, cell=False)
E = sm.EigenDecomposition(L, [[2, 1], [1, 2]], 14, 36, size=11)

sx.background(t.bg)
sx.add(L, E)
sx.wait(0.5)
for step in E.steps():
    sx.play(step, duration=1.8)
    sx.wait(0.3)
sx.wait(0.6)
sx.play(sx.FadeOut(E), L.reset(), duration=1.2)
S = sm.SVD(L, [[1, 2], [-0.5, 1.5]], 14, 36, size=11)
sx.add(S)
sx.wait(0.4)
for step in S.steps():
    sx.play(step, duration=1.8)
    sx.wait(0.3)
sx.wait(1.0)
sx.Anim("factorizations", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline
