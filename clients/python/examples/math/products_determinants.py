"""Matrix arithmetic played out: a product entry by entry (row · column lit, the dot product written, the entry
popping in), then determinants: the 2×2 cross rule, Sarrus' six diagonals, and a cofactor expansion with each minor
left lit.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/products_determinants.py (writes figs/*.mp4).
"""
from splinx import draw as sx
import splinx.math as sm

W, H = 480, 270
t = sm.math_theme()
AB = sm.MatMul([[1, 2], [3, 4]], [[5, 6], [7, -8]], 120, 95, size=16)

sx.background(t.bg)
sx.add(AB)
for step in AB.steps():
    sx.play(step, duration=1.5)
sx.play(AB.done(), duration=0.5)
sx.wait(0.6)
sx.play(sx.FadeOut(AB), duration=0.6)

D2 = sm.Determinant([[3, 1], [2, 4]], 40, 80, size=16)
D3 = sm.Determinant([[2, 1, 3], [0, 4, 1], [5, 2, 0]], 40, 185, size=15, method="sarrus")
sx.add(D2)
for step in D2.steps():
    sx.play(step, duration=1.0)
sx.add(D3)
for step in D3.steps():
    sx.play(step, duration=1.0)
sx.wait(0.6)
sx.play(sx.FadeOut(D2), sx.FadeOut(D3), duration=0.6)

D4 = sm.Determinant([[2, 1, 3], [0, 4, 1], [5, 2, 0]], 40, 120, size=17, method="cofactor", where="below")
sx.add(D4)
for step in D4.steps():
    sx.play(step, duration=1.4)
sx.wait(1.0)
sx.Anim("products_determinants", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline
