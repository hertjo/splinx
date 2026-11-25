import json
import os
import shutil
import struct
import tempfile

import numpy as np
from PIL import Image

from splinx import draw as sx
from splinx.anim import frames, space



def backdrop(w, h):
    """The dark room behind the table: a soft vertical gradient, warmer and lighter towards the top."""
    t = np.linspace(0, 1, 64)[:, None, None]
    sx.image((255 * ((1 - t) * np.array([0.20, 0.16, 0.13]) + t * np.array([0.07, 0.06, 0.05]))).astype(np.uint8),
             0, 0, w, h, smooth=True)

def blender_edit(path):
    """Stands in for a round of changes in Blender and a new export to the same file: the lemon deleted and the
    nautilus moved 6 cm to the left (the file's JSON edited in place)."""
    data = bytearray(open(path, "rb").read())
    n = struct.unpack_from("<I", data, 12)[0]
    doc = json.loads(data[20:20 + n])
    lemon = next(i for i, nd in enumerate(doc["nodes"]) if nd.get("name") == "Lemon")
    for sc in doc["scenes"]:
        sc["nodes"] = [i for i in sc["nodes"] if i != lemon]
    for nd in doc["nodes"]:
        if nd.get("name") in ("Nautilus", "Shell Stand"):
            nd["translation"][0] -= 0.06
    text = json.dumps(doc).encode()
    text += b" " * (-len(text) % 4)
    out = data[:12] + struct.pack("<II", len(text), 0x4E4F534A) + text + data[20 + n:]
    struct.pack_into("<I", out, 8, len(out))
    open(path, "wb").write(out)


# The scene is refreshed after the file changed: members keep their ids, so a label pinned to the shell, a line to the
# Sun and a new colour on the Klein bottle stay; the lemon, gone from the file, goes from the scene. Before and after.
INK, CREAM = "#1E1A17", "#F3EEE6"
tmp = tempfile.mkdtemp()
shutil.copy("still-life.glb", "my-scene.glb")
with sx.doc("scene", 640, 360, out=tmp):
    backdrop(640, 360)
    room = sx.import_scene("my-scene.glb", animation=False, detail=20000)
    s = sx.session()
    before = {m.name: m.id for m in room}
    s.ex("paint.setFill", ids=[room.member("Klein Bottle").id], color="#E8A33D")
    x, y, z = room.member("Nautilus").at()
    tag = s.ex("text.create", x=x - 12, y=y, text="Nautilus", size=5)["id"]
    s.ex("paint.setFill", ids=[tag], color=CREAM)
    room.add(tag, z=z + 0.09 * room.scale, face=True)
    space.line([room.member("Nautilus"), room.member("Sun")], width=1.2, color="#8CA8FF", dash=[4, 3])
    frames.render_frames(os.path.join(tmp, "before"), format="png", start=0, end=0, scale=2)
    blender_edit("my-scene.glb")
    room.refresh()
    frames.render_frames(os.path.join(tmp, "after"), format="png", start=0, end=0, scale=2)
    after = {m.name: m.id for m in room}
    print("kept ids:", sum(before[k] == v for k, v in after.items()), "of", len(after))
    print("gone:", sorted(set(before) - set(after)))

with sx.doc("3d-import-blender-refresh", 980, 300):
    backdrop(980, 300)
    for k, (what, label) in enumerate((("before", "edited in Splinx"), ("after", "refreshed after the Blender edit"))):
        im = np.asarray(Image.open(os.path.join(tmp, what, "f-00001.png")).convert("RGB"))
        sx.image(im, 10 + k * 485, 10, 475, 267.2, smooth=True)
        sx.text(label, 10 + k * 485 + 237, 294, 12, CREAM, anchor="center")
    sx.session().ex("document.export", path=os.path.join(sx.OUT, "3d-import-blender-refresh.png"), ppi=216)
