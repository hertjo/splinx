import os
import tempfile

import numpy as np
from PIL import Image
from splinx import Session
from splinx import draw as sx

# One block (60 points on every side) with its shadow on the floor 40 points below it, drawn by the engine at four
# settings of the light's Softness s. The shadow's edge is blurred with radius r = s (0.05 S + 0.2 d), S the solid's
# largest size and d the distance to the floor, so a farther floor softens the shadow more, as a real penumbra widens
# with the distance from the caster. At s = 0 the shadow is the exact cast shape. The blur is a raster effect, so the
# blocks are rendered by the engine to pixels (at four times the page's resolution) and placed as one picture.
INK, DIM = "#16143C", "#6B6F86"
SIZE, GAP = 60.0, 40.0
W, H, TOP = 680.0, 150.0, 0.0
SOFT = (0, 30, 60, 100)


def render():
    s = Session()
    s.sources = False
    s.ex("file.new", width=W, height=H)
    try:
        for k, soft in enumerate(SOFT):
            cx = 85 + 170 * k
            s.ex("shape.rectangle", x=cx - 30, y=28, width=SIZE, height=SIZE)
            s.ex("paint.setFill", color="#C8D2F4")
            s.ex("effect.apply", effect="threeD.extrude", params=dict(
                depth=SIZE, rotateX=-26, rotateY=32, rotateZ=0, shadow=True, shadowPosition="below", shadowDistance=GAP,
                shadowDarkness=60, lightSoftness=soft, lightAngle=110, lightHeight=58))
        path = os.path.join(tempfile.mkdtemp(), "blocks.png")
        s.ex("file.export", path=path, scale=4)
        return np.asarray(Image.open(path).convert("RGBA"))
    finally:
        s.close()


pixels = render()
with sx.doc("bg-shadow-softness", W, 202):
    sx.image(pixels, 0, TOP, W, H, smooth=True)
    for k, s in enumerate(SOFT):
        cx = 85 + 170 * k
        r = s / 100 * (0.05 * SIZE + 0.2 * GAP)
        sx.tex(f"$s = {s / 100:g}$", cx, 168, 14, INK, anchor="center")
        sx.text(f"r = {r:.1f} pt", cx, 190, 13, DIM, anchor="center")
