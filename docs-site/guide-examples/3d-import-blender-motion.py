import os

import numpy as np

from splinx import draw as sx

# Blender's keyframes as Timeline keys: the planets turn at rates set by Kepler's third law (each arm's period
# grows as its length to the power 3/2), the Moon circles the Earth and the camera arcs 10° round the table (5 s).

def backdrop(w, h):
    """The dark room behind the table: a soft vertical gradient, warmer and lighter towards the top."""
    t = np.linspace(0, 1, 64)[:, None, None]
    sx.image((255 * ((1 - t) * np.array([0.20, 0.16, 0.13]) + t * np.array([0.07, 0.06, 0.05]))).astype(np.uint8),
             0, 0, w, h, smooth=True)

with sx.doc("3d-import-blender-motion", 960, 540):
    backdrop(960, 540)
    room = sx.import_scene("still-life.glb")
    a = room.animation
    print(f"{a['duration']:g} s, {a['members']} members keyed")
    s = sx.session()
    s.ex("anim.settings", duration=a["duration"], fps=30)
    s.ex("anim.export", path=os.path.join(sx.OUT, "3d-import-blender-motion.mp4"), scale=2)
