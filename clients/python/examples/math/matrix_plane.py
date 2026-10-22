"""A matrix that drives the plane: its entries tick from the identity to a shear, a symmetric stretch and a rotation,
and the grid follows live; lighting a column glows the basis vector it is the image of.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/matrix_plane.py (writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx
import splinx.math as sm

W, H = 480, 270
t = sm.math_theme()
P = sx.Plot(170, 0, 310, 270, (-2.9, 2.9), (-2.5, 2.5))
A = sm.Matrix([[1, 0], [0, 1]], 85, 135, size=20, anchor="center")
L = sm.LinearMap(P, A, det=(180, 24))
c, s = np.cos(np.radians(30)), np.sin(np.radians(30))

sx.background(t.bg)
sx.add(L, A)
sx.wait(0.5)
sx.play(A.to([[1, 1], [0, 1]]), duration=1.8)
sx.play(A.highlight_column(0), duration=0.7)
sx.play(A.unhighlight(), A.highlight_column(1, color=t.violet), duration=0.7)
sx.play(A.unhighlight(), A.to([[2, 1], [1, 2]]), duration=1.8)
sx.wait(0.4)
sx.play(A.to([[c, -s], [s, c]]), duration=1.8)
sx.wait(0.4)
sx.play(A.to([[1, 0], [0, 1]]), duration=1.5)
sx.wait(0.5)
sx.Anim("matrix_plane", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline
