import os
import tempfile

import numpy as np
from PIL import Image

from splinx import draw as sx
from splinx.anim import frames, keys

# One file, four looks, crossfaded on the Timeline: the scene imported four times into one document, the same
# members drawn as technical line art (outlines and creases), as a flat poster in a palette, as shaded vector faces,
# and ray traced in the room the Blender render was lit by (traced once, as a still).
INK = "#1E1A17"
POSTER = {"brass": "#E0A458", "glass": "#9FD8CB", "cloth": "#2F4B7C", "wood": "#6B4330", "paper": "#F2E3C9",
          "red": "#C8453B", "gold": "#F2C94C"}



def backdrop(w, h):
    """The dark room behind the table: a soft vertical gradient, warmer and lighter towards the top."""
    t = np.linspace(0, 1, 64)[:, None, None]
    sx.image((255 * ((1 - t) * np.array([0.20, 0.16, 0.13]) + t * np.array([0.07, 0.06, 0.05]))).astype(np.uint8),
             0, 0, w, h, smooth=True)

def look(name):
    """A poster colour for a member, by what it is."""
    n = name.lower()
    for key, words in (("glass", ("glass", "carafe", "water", "stopper", "klein", "lense")), ("cloth", ("velvet",)),
                       ("wood", ("table", "walnut", "base")), ("red", ("pomegranate", "binding", "mars", "saturn")),
                       ("gold", ("lemon", "sun", "jupiter", "venus")), ("paper", ("nautilus", "sphere", "moon", "mercury", "earth"))):
        if any(w in n for w in words):
            return POSTER[key]
    return POSTER["brass"]


tmp = tempfile.mkdtemp()
with sx.doc("3d-import-blender-styles", 960, 540):
    backdrop(960, 540)
    s = sx.session()
    lines = sx.import_scene("still-life.glb", animation=False)
    lines.set(render="wireframe", wire_edges="outline", wire_hidden="hide", wire_color="#F3EEE6", wire_width=0.7)
    poster = sx.import_scene("still-life.glb", animation=False)
    for m in poster:
        m.set(material="matte", texture=None)
        s.ex("paint.setFill", ids=[m.id], color=look(m.name))
    poster.set(lights="soft", ambient=70, shadows=False)
    shaded = sx.import_scene("still-life.glb", animation=False)        # vector faces, shaded
    traced = sx.import_scene("still-life.glb", animation=False)
    traced.set(render="raytraced", samples=32, denoise=True,
               environment={"file": "reading_room_1k.hdr", "rotate": 110, "strength": 35, "keepLights": True})
    # the ray-traced look is traced once, as a still, and crossfaded in as a picture
    frames.render_frames(os.path.join(tmp, "traced"), format="png", start=0, end=0, scale=2)
    s.ex("object.hide", ids=[traced.id])
    picture = sx.image(np.asarray(Image.open(os.path.join(tmp, "traced", "f-00001.png")).convert("RGB")), 0, 0, 960, 540,
                       smooth=True)
    # crossfades: line art, the poster, shaded vector faces, then the ray-traced render
    for look, t in ((poster.id, 2.2), (shaded.id, 4.6), (picture, 7.0)):
        keys.key(look, "opacity", 0.0, 0, ease="hold")
        keys.key(look, "opacity", t, 0, ease="smooth")
        keys.key(look, "opacity", t + 1.0, 100)
    s.ex("anim.settings", duration=10.0, fps=30)
    s.ex("anim.export", path=os.path.join(sx.OUT, "3d-import-blender-styles.mp4"), scale=2)
