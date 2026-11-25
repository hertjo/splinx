import os
import tempfile

import numpy as np
from PIL import Image

from splinx import draw as sx
from splinx.anim import frames

# Members by their Blender names, edited as any Splinx object: the brass recoloured from a palette, the lemon turned
# to glass, the pomegranate moved across the cloth, the pocket watch hidden. Before and after, through the same camera.
INK, CREAM = "#1E1A17", "#F3EEE6"
PALETTE = ["#4C9F8A", "#3F7CAC", "#C8553D", "#E0A458", "#8E5572"]     # one colour per arm of the orrery

def backdrop(w, h):
    """The dark room behind the table: a soft vertical gradient, warmer and lighter towards the top."""
    t = np.linspace(0, 1, 64)[:, None, None]
    sx.image((255 * ((1 - t) * np.array([0.20, 0.16, 0.13]) + t * np.array([0.07, 0.06, 0.05]))).astype(np.uint8),
             0, 0, w, h, smooth=True)

tmp = tempfile.mkdtemp()

with sx.doc("scene", 640, 360, out=tmp):
    backdrop(640, 360)
    room = sx.import_scene("still-life.glb", animation=False, detail=20000)
    s = sx.session()
    frames.render_frames(os.path.join(tmp, "before"), format="png", start=0, end=0, scale=2)
    for colour, arm in zip(PALETTE, ("Mercury", "Venus", "Earth", "Jupiter", "Saturn")):
        ids = [m.id for m in room if m.name.startswith(arm) and m.name != arm]      # its sleeve, rod, joint and post
        s.ex("paint.setFill", ids=ids, color=colour)
    room.member("Lemon").set(material="glass", opacity=30, texture=None)
    s.ex("paint.setFill", ids=[room.member("Lemon").id], color="#F5E27A")
    s.ex("object.move", ids=[room.member("Pomegranate").id], dx=-30, dy=10)
    s.ex("object.hide", ids=[room.groups["Pocket Watch"]])           # the watch: a group of its two materials
    frames.render_frames(os.path.join(tmp, "after"), format="png", start=0, end=0, scale=2)

with sx.doc("3d-import-blender-edit", 980, 300):
    backdrop(980, 300)
    for k, (what, label) in enumerate((("before", "as imported"), ("after", "edited in Splinx"))):
        im = np.asarray(Image.open(os.path.join(tmp, what, "f-00001.png")).convert("RGB"))
        sx.image(im, 10 + k * 485, 10, 475, 267.2, smooth=True)
        sx.text(label, 10 + k * 485 + 237, 294, 12, CREAM, anchor="center")
    sx.session().ex("document.export", path=os.path.join(sx.OUT, "3d-import-blender-edit.png"), ppi=216)
