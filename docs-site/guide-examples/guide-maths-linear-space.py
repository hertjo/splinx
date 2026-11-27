import os

from splinx import draw as sx

# A shear of space, natively: the unit cube becomes a parallelepiped under [[1, 0, 0.8], [0, 1, 0.5], [0, 0, 1]]
# while the camera turns. The lattice, the basis arrows (sky, violet, lilac) and the cube's edges are lines of one 3D
# scene drawn from the matrix each frame; the volume, det = 1, does not change.
W, H = 960, 540
with sx.doc("guide-maths-linear-space", W, H):
    sx.rect(0, 0, W, H, fill="#08072A", stroke=None)
    s = sx.session()
    r = s.ex("math.linearSpace", matrix=[[1, 0, 0.8], [0, 1, 0.5], [0, 0, 1]], t=0, unit=70, lattice=2, lineWidth=1.3,
             arrowWidth=2.6)
    g = r["id"]
    for t, v, ease in ((0.6, 0.0, "smooth"), (3.4, 1.0, "smooth"), (5.0, 1.0, "smooth"), (7.8, 0.0, "smooth")):
        s.ex("anim.setKey", ids=[g], prop="effect:math.linearSpace:/t", t=t, value=v, ease=ease)
    s.ex("anim.setKey", ids=[g], prop="effect:threeD.scene:/rotateZ", t=0, value=15, ease="linear")
    s.ex("anim.setKey", ids=[g], prop="effect:threeD.scene:/rotateZ", t=8.4, value=75)
    s.ex("anim.settings", duration=8.4, fps=30)
    s.ex("anim.export", path=os.path.join(sx.OUT, "guide-maths-linear-space.mp4"), scale=2, audio=False)
