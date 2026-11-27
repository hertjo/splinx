"""A shear of space, native and keyable: the lattice on the three coordinate planes, the basis arrows and the unit
cube going to a parallelepiped under a 3×3 matrix, with its signed volume, while the camera orbits. The lines are
members of a 3D scene drawn from the matrix each frame, so they share the scene's camera and depth order.

Run from the app's Script panel to watch it on the Timeline, or: python examples/math/shear_3d_live.py (writes
figs/shear_3d_live.mp4).
"""
import os

from splinx import draw as sx

W, H = 960, 540

with sx.doc("shear_3d_live", W, H):
    sx.background("#08072A")
    s = sx.session()
    r = s.ex("math.linearSpace", matrix=[[1, 0, 0.8], [0, 1, 0.5], [0, 0, 1]], t=0, unit=60, lattice=2, eigen=True)
    scene = r["id"]
    for t, v in [(0, 0.0), (3, 1.0)]:
        s.ex("anim.setKey", ids=[scene], prop="effect:math.linearSpace:/t", t=t, value=v, ease="smooth")
    s.ex("anim.setKey", ids=[scene], prop="effect:threeD.scene:/rotateZ", t=0, value=20, ease="linear")
    s.ex("anim.setKey", ids=[scene], prop="effect:threeD.scene:/rotateZ", t=6, value=80)
    s.ex("anim.settings", duration=6, fps=30)
    os.makedirs(sx.OUT, exist_ok=True)
    s.ex("anim.export", path=os.path.join(sx.OUT, "shear_3d_live.mp4"), scale=1)
