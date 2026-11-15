import numpy as np
from splinx import draw as sx

y, x = np.mgrid[0:200, 0:300]
rng = np.random.default_rng(1)
cells = sum(np.exp(-((x - cx) ** 2 + (y - cy) ** 2) / 260) for cx, cy in rng.uniform(20, 280, (24, 2)) * [1, 0.62])
img = (np.stack([0.2 * cells, cells, 0.4 * cells], -1).clip(0, 1) * 255).astype(np.uint8)

with sx.doc("images-image-trace", 380, 160):
    s = sx.session()
    sx.image(img, 20, 20, 165, 110, smooth=True)                 # the pixels
    traced = sx.image(img, 200, 20, 165, 110, smooth=True).result["ids"][0]   # a copy to trace
    r = s.ex("imageTrace.makeAndExpand", id=traced, preset="3 Colors")
    for x0, label in ((20, "image, 300 × 200 px"), (200, f"traced: {r['paths']} paths, {r['colors']} colours")):
        s.queue("text.create", x=x0, y=150, size=8, color="#555B6E", text=label)
