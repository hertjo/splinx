import numpy as np
from splinx import draw as sx

y, x = np.mgrid[0:200, 0:300]
rng = np.random.default_rng(1)
cells = sum(np.exp(-((x - cx) ** 2 + (y - cy) ** 2) / 260) for cx, cy in rng.uniform(20, 280, (24, 2)) * [1, 0.62])
img = (np.stack([0.2 * cells, cells, 0.4 * cells], -1).clip(0, 1) * 255).astype(np.uint8)

with sx.doc("images-masks", 380, 170):
    s = sx.session()
    # a clipping mask: the top object's outline cuts the image below it
    a = sx.image(img, 20, 20, 165, 110).result["ids"][0]
    disc = sx.circle(102, 75, 52, fill="#ffffff", stroke=None)
    s.queue("select.set", ids=[a, disc.id])
    s.queue("object.clippingMask.make")
    s.queue("text.create", x=50, y=158, size=8, color="#555B6E", text="clipping mask (circle)")
    # an opacity mask: the mask's brightness becomes the image's opacity
    b = sx.image(img, 200, 20, 165, 110).result["ids"][0]
    ramp = sx.rect(200, 20, 165, 110, fill="#ffffff", stroke=None)
    s.queue("paint.setFill", ids=[ramp.id], gradient={"kind": "linear", "angle": 0, "stops": [
        {"offset": 0, "color": "#ffffff"}, {"offset": 1, "color": "#000000"}]})
    s.queue("transparency.makeOpacityMask", ids=[b, ramp.id])
    s.queue("text.create", x=228, y=158, size=8, color="#555B6E", text="opacity mask (white to black)")
    s.queue("select.none")
