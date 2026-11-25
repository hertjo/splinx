import os
import tempfile

import numpy as np
from PIL import Image

from splinx import draw as sx
from splinx.anim import frames


def backdrop(w, h):
    """The dark room behind the table: a soft vertical gradient, warmer and lighter towards the top."""
    t = np.linspace(0, 1, 64)[:, None, None]
    sx.image((255 * ((1 - t) * np.array([0.20, 0.16, 0.13]) + t * np.array([0.07, 0.06, 0.05]))).astype(np.uint8),
             0, 0, w, h, smooth=True)


# Blender's Cycles render beside the two Splinx renders of the imported file, through the same camera. The two Splinx
# renders are also written at full size (3d-import-blender-vector.png, 3d-import-blender-raytraced.png), for the page's
# before-and-after slider.
tmp = tempfile.mkdtemp()
shots = {}
for mode in ("vector", "raytraced"):
    with sx.doc(mode, 640, 360, out=tmp):
        backdrop(640, 360)
        room = sx.import_scene("still-life.glb", animation=False, detail=20000)
        if mode == "raytraced":
            room.set(render="raytraced", samples=32, denoise=True,
                     environment={"file": "reading_room_1k.hdr", "rotate": 110, "strength": 35, "keepLights": True})
        frames.render_frames(os.path.join(tmp, mode), format="png", start=0, end=0, scale=3)
        shots[mode] = os.path.join(sx.OUT, f"3d-import-blender-{mode}.png")
        Image.open(os.path.join(tmp, mode, "f-00001.png")).convert("RGB").save(shots[mode])
        room.set(render="vector")          # (the PDF the script also writes needs no second trace)


with sx.doc("3d-import-blender-compare", 980, 220):
    for k, (path, label) in enumerate((("still-life-blender.jpg", "Blender, Cycles"),
                                       (shots["vector"], "Splinx, vector"), (shots["raytraced"], "Splinx, ray traced"))):
        x = 10 + k * 325
        sx.image(np.asarray(Image.open(path).convert("RGB").resize((640, 360))), x, 10, 310, 174.4, smooth=True)
        sx.text(label, x + 155, 205, 12, "#16143C", anchor="center")
