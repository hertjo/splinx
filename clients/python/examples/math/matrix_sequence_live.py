"""Composition step by step, native and keyable: a plane under a shear, then a quarter turn of what is there, then
both undone in turn. Each move runs along the engine's matrix path (the turn turns rigidly, the shear goes
straight), and an equation beside the plane shows each matrix, its steps timed to the plane's so the typeset matrix
changes as the grid does. Nothing is redrawn by Python: the document's Linear Map effect draws every frame, in the
app and in the exported video.

Run from the app's Script panel to watch it on the Timeline, or: python examples/math/matrix_sequence_live.py (writes
figs/matrix_sequence_live.mp4).
"""
import os

from splinx import draw as sx
import splinx.math as sm

W, H = 960, 540

with sx.doc("matrix_sequence_live", W, H):
    sx.background("#08072A")
    P = sx.Plot(40, 40, 600, 460, (-5, 5), (-3.83, 3.83))
    L = sm.linear_plane(P, eigen=True)
    s = sx.session()
    s.ex("math.linearSequence", id=L.id, apply=[[[1, 1], [0, 1]], [[0, -1], [1, 0]]], inverse=True, duration=1.5,
         hold=0.6, equation={"x": 680, "y": 270, "size": 22, "color": "#ECE9FF"})
    s.ex("anim.settings", duration=9, fps=30)
    os.makedirs(sx.OUT, exist_ok=True)
    s.ex("anim.export", path=os.path.join(sx.OUT, "matrix_sequence_live.mp4"), scale=1)
