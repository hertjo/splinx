# Examples for splinx.look. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% finish
import base64
import io
import numpy as np
from PIL import Image
from splinx import draw as sx

def scene():
    sx.background("#101028")
    for i, c in enumerate(["#56C2FF", "#FFB347", "#FF6B9A"]):
        sx.circle(55 + 70 * i, 70, 26, fill=c, stroke=None)

shots = []
for preset in ("neutral", "glow", "noir"):
    with sx.doc(f"finish-{preset}", 220, 140, out="work"):
        scene()
        sx.finish(preset)                          # the finish pass of this figure
        s = sx.session()
        s.flush()
        png = s.ex("document.export", format="png")   # pixel exports carry the finish
        shots.append(np.asarray(Image.open(io.BytesIO(base64.b64decode(png["dataBase64"]))).convert("RGB")))

with sx.doc("look-finish", 690, 170):
    for i, (im, name) in enumerate(zip(shots, ("neutral", "glow", "noir"))):
        sx.image(im, 10 + 225 * i, 10, 220, 140, smooth=True)
        sx.text(name, 120 + 225 * i, 166, 12, anchor="center")
