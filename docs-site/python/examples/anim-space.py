# Examples for splinx.anim.space. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is
# shown.

# %% place
from splinx import draw as sx
from splinx.anim import space

# the same card and label in a scene, the label lying in the page (left) and facing the camera (right)
with sx.doc("space-place", 460, 200):
    s = sx.session()
    for k, face in enumerate((False, True)):
        card = sx.rect(60 + 230 * k, 70, 120, 70, fill="#3B5BDB", stroke=None)
        s.ex("effect.apply", effect="threeD.extrude", ids=[card.id], params={"depth": 20})
        label = s.ex("text.create", x=88 + 230 * k, y=110, text="engine", size=16)["id"]
        space.place(label, z=10, face=face)
        space.scene([card, label], tilt=58, turn=25)
        sx.text("lying in its plane" if not face else "facing the camera", 120 + 230 * k, 190, 10, "#6C6A8E", anchor="center")

# %% scene
from splinx import draw as sx
from splinx.anim import space

# one row of blocks under three cameras: turned 0°, 30° and 60°
with sx.doc("space-scene", 560, 170):
    s = sx.session()
    for k, turn in enumerate((0, 30, 60)):
        blocks = [sx.rect(40 + 185 * k + 38 * j, 60, 30, 30, fill=("#3B5BDB", "#E8590C", "#16143C")[j], stroke=None) for j in range(3)]
        for b in blocks:
            s.ex("effect.apply", effect="threeD.extrude", ids=[b.id], params={"depth": 30})
        space.scene(blocks, tilt=55, turn=turn)
        sx.text(f"turn {turn}°", 95 + 185 * k, 160, 10, "#6C6A8E", anchor="center")

# %% frame
import os
import tempfile

import numpy as np
from PIL import Image
from splinx import draw as sx
from splinx.anim import frames, keys, space

tmp = tempfile.mkdtemp()
with sx.doc("tour", 480, 270, out=tmp):
    s = sx.session()
    blocks = [sx.rect(90 + 110 * k, 110, 70, 70, fill=c, stroke=None) for k, c in enumerate(["#3B5BDB", "#E8590C", "#2F9E44"])]
    for b in blocks:
        s.ex("effect.apply", effect="threeD.extrude", ids=[b.id], params={"depth": 50})
    stage = space.scene(blocks, tilt=50, turn=20)
    print(space.frame(stage, t=0))                  # the whole scene fills the artboard
    print(space.frame(blocks[2], t=2, margin=0.15))  # then the camera pans and zooms to the right block
    keys.settings(duration=2)
    shots = []
    for t in (0, 1, 2):
        frames.render_frames(os.path.join(tmp, str(t)), start=t, end=t, scale=1)
        shots.append(np.asarray(Image.open(os.path.join(tmp, str(t), "f-00001.png")).convert("RGB")))

with sx.doc("frame", 640, 140):                      # the move at 0, 1 and 2 s, as rendered
    for k, img in enumerate(shots):
        sx.image(img, 10 + 210 * k, 10, 200, 112, smooth=True)
        sx.rect(10 + 210 * k, 10, 200, 112, fill=None, stroke="#D9D7E2", width=0.7)
        sx.text(f"{k} s", 110 + 210 * k, 136, 9, "#6C6A8E", anchor="center")
