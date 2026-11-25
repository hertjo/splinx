import os

import numpy as np

from splinx import draw as sx

# The same scene ray traced: the file's two lights, and the room the Blender render was lit by as the surroundings
# (the same CC0 HDR image), so the brass reflects it and the glass and water refract it.

def backdrop(w, h):
    """The dark room behind the table: a soft vertical gradient, warmer and lighter towards the top."""
    t = np.linspace(0, 1, 64)[:, None, None]
    sx.image((255 * ((1 - t) * np.array([0.20, 0.16, 0.13]) + t * np.array([0.07, 0.06, 0.05]))).astype(np.uint8),
             0, 0, w, h, smooth=True)

with sx.doc("3d-import-blender-traced", 960, 540):
    backdrop(960, 540)
    room = sx.import_scene("still-life.glb")
    room.set(render="raytraced", samples=32, denoise=True,
             environment={"file": "reading_room_1k.hdr", "rotate": 110, "strength": 35, "keepLights": True})
    sx.session().ex("document.export", path=os.path.join(sx.OUT, "3d-import-blender-traced.png"), ppi=108)
    room.set(render="vector")          # (the PDF the script also writes needs no second trace)
