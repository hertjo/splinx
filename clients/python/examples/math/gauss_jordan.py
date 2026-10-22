"""Gauss–Jordan, step by step: the identity slides in beside A, each row operation shows its arithmetic (k·R_src
flies into room opened beside the target row, then the entries pop to their sums), pivots light up, and A⁻¹ slides
out alone; then it is transposed, entries flying across the diagonal.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/gauss_jordan.py (writes figs/*.mp4).
"""
from splinx import draw as sx
import splinx.math as sm

W, H = 480, 270
t = sm.math_theme()
A = sm.Matrix([[2, 1, 1], [4, 3, 3], [8, 7, 9]], 40, 135, size=16)

sx.background(t.bg)
sx.add(A)
sx.wait(0.4)
for step in A.inverse():
    sx.play(step, duration=1.4)
    sx.wait(0.2)
sx.play(A.highlight(range(0, 3), range(0, 3), style="box", color=t.lilac), duration=0.6)
sx.wait(0.6)
sx.play(A.unhighlight(), duration=0.4)
sx.play(A.transpose(), duration=1.6)
sx.wait(0.8)
sx.Anim("gauss_jordan", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline
