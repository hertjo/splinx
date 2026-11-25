import os

import numpy as np

from splinx import draw as sx

# The imported and edited scene written out: a frame as SVG and PDF (vector faces stay vector), the Blender animation
# as a video, and the 3D solids themselves as glTF (threeD.export) for Blender or any 3D tool, read in again here to
# show the round trip: the amber Klein bottle and the gold sphere come back with their materials.

def backdrop(w, h):
    """The dark room behind the table: a soft vertical gradient, warmer and lighter towards the top."""
    t = np.linspace(0, 1, 64)[:, None, None]
    sx.image((255 * ((1 - t) * np.array([0.20, 0.16, 0.13]) + t * np.array([0.07, 0.06, 0.05]))).astype(np.uint8),
             0, 0, w, h, smooth=True)

with sx.doc("scratch", 960, 540):
    backdrop(960, 540)
    room = sx.import_scene("still-life.glb")
    s = sx.session()
    s.ex("paint.setFill", ids=[room.member("Klein Bottle").id], color="#E8A33D")
    room.member("Marble Sphere").set(material="metal", roughness=12)
    s.ex("paint.setFill", ids=[room.member("Marble Sphere").id], color="#E2B65C")
    s.ex("document.export", path=os.path.abspath("frame.svg"))
    s.ex("document.export", path=os.path.abspath("frame.pdf"))
    s.ex("anim.settings", duration=2.0, fps=30)
    s.ex("anim.export", path=os.path.abspath("orrery.mp4"), scale=1)
    r = s.ex("threeD.export", ids=[room.id], path=os.path.abspath("edited.glb"))
    for f in ("frame.svg", "frame.pdf", "orrery.mp4", "edited.glb"):
        print(f"{f}: {os.path.getsize(f) / 1e6:.1f} MB")
    print(f"{r['solids']} solids, {r['triangles']} triangles in edited.glb")

with sx.doc("3d-import-blender-export", 960, 540):
    backdrop(960, 540)
    again = sx.import_scene("edited.glb", cameras=False)
    again.set(rotate_x=62, rotate_z=-14, perspective=30)
    print(len(again.members), "members read back")
    sx.session().ex("document.export", path=os.path.join(sx.OUT, "3d-import-blender-export.png"), ppi=216)
