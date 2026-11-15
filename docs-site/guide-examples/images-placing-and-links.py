import os
import tempfile

import numpy as np
from PIL import Image
from splinx import draw as sx

# a stand-in micrograph, written to a file as an instrument would
y, x = np.mgrid[0:200, 0:300]
rng = np.random.default_rng(1)
cells = sum(np.exp(-((x - cx) ** 2 + (y - cy) ** 2) / 260) for cx, cy in rng.uniform(20, 280, (24, 2)) * [1, 0.62])
rgb = np.stack([0.2 * cells, cells, 0.4 * cells], -1).clip(0, 1)
path = os.path.join(tempfile.mkdtemp(), "field-07.png")
Image.fromarray((rgb * 255).astype(np.uint8)).save(path)

with sx.doc("images-placing-and-links", 360, 170):
    s = sx.session()
    # linked: the document keeps the file's path; edit the PNG and Update Link reads it again
    s.queue("file.place", path=path, link=True, rect=[20, 20, 180, 120])
    info = s.ex("links.list")["links"][0]
    s.queue("text.create", x=20, y=158, size=8, color="#555B6E",
            text=f"{info['name']}  ·  {info['status']}  ·  linked")
    # embedded: the pixels live in the document
    sx.image((rgb * 255).astype(np.uint8), 220, 20, 120, 80)
    s.queue("text.create", x=220, y=118, size=8, color="#555B6E", text="the same pixels, embedded")
