# Examples for splinx.scratch. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% tempdir
import os
import numpy as np
from PIL import Image
from splinx import draw as sx
from splinx.scratch import tempdir

with tempdir() as tmp:                         # removed when the block ends
    path = os.path.join(tmp, "noise.png")
    y, x = np.mgrid[0:64, 0:64]
    Image.fromarray(((np.sin(x / 5) * np.cos(y / 7) + 1) * 127).astype(np.uint8)).save(path)
    im = np.asarray(Image.open(path).convert("RGB"))
    name = os.path.basename(tmp)
gone = not os.path.exists(path)
with sx.doc("scratch-tempdir", 320, 150):
    sx.image(im, 20, 20, 100, 100, smooth=True)
    sx.text("made in a scratch folder:", 135, 50, 9, color="#6C6A8E")
    sx.text(name, 135, 68, 8, maxw=175)
    sx.text(f"removed afterwards: {gone}", 135, 92, 10)
