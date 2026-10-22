"""A matrix times a vector, built column by column: [[1, 2], [3, 1]]·(2, 1) = 2·a₁ + 1·a₂, tip to tail on the bent
plane. Then a change of basis: the shear A seen in the basis b₁ = (1, 1), b₂ = (−1, 1) is B⁻¹AB, played as B, A, B⁻¹.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/matvec_basis.py (writes figs/*.mp4).
"""
from splinx import draw as sx
import splinx.math as sm

W, H = 480, 270
t = sm.math_theme()
P = sx.Plot(0, 0, W, H, (-4.0, 12.9), (-1.2, 8.3))
A = [[1, 2], [3, 1]]
L = sm.LinearMap(P, cell=False, det=False, labels=False)
mv = sm.MatVec(L, (2, 1), eq=(14, 34), size=11)

sx.background(t.bg)
sx.add(L, mv)
sx.play(L.to(A), duration=2.0)
for step in mv.steps():
    sx.play(step, duration=1.3)
    sx.wait(0.3)
sx.wait(1.0)
sx.play(sx.FadeOut(mv), L.reset(), duration=1.5)

Q = sx.Plot(0, 0, W, H, (-4.8, 4.8), (-2.7, 2.7))
M = sm.LinearMap(Q, det=False, labels=False)
cb = sm.ChangeOfBasis(M, [[1, 1], [0, 1]], [[1, -1], [1, 1]], eq=(14, 34), size=12)
sx.remove(L)
sx.add(M, cb)
sx.play(cb.show(), duration=1.0)
for step in cb.steps():
    sx.play(step, duration=1.8)
    sx.wait(0.4)
sx.wait(1.0)
sx.Anim("matvec_basis", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline
