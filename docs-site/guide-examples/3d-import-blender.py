import os

import numpy as np

from splinx import draw as sx

# The still life built in Blender (docs-site/scripts/blender_still_life.py), exported as glTF Binary and imported as a
# live 3D scene seen through the Blender camera: one member per Blender object, drawn as vector faces.

def backdrop(w, h):
    """The dark room behind the table: a soft vertical gradient, warmer and lighter towards the top."""
    t = np.linspace(0, 1, 64)[:, None, None]
    sx.image((255 * ((1 - t) * np.array([0.20, 0.16, 0.13]) + t * np.array([0.07, 0.06, 0.05]))).astype(np.uint8),
             0, 0, w, h, smooth=True)

with sx.doc("3d-import-blender", 960, 540):
    backdrop(960, 540)
    # detail: up to 20,000 vector faces per member (8000 by default), so the shell keeps every textured face
    room = sx.import_scene("still-life.glb", detail=20000)
    print(len(room.members), "members,", sum(m.triangles for m in room), "triangles")
    for name in ("Nautilus", "Klein Bottle", "Earth", "Pomegranate", "Velvet Cloth"):
        m = room.member(name)
        print(f"{m.name}: {m.triangles} triangles, texture {m.texture}")
    print("camera:", room.camera["name"], "lights:", [l["name"] for l in room.lights])
    sx.session().ex("document.export", path=os.path.join(sx.OUT, "3d-import-blender.png"), ppi=216)
