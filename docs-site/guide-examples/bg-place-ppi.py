import numpy as np
from splinx import draw as sx

# The same 5 mm wide detail of a micrograph printed at four effective resolutions. Effective PPI is the
# file's pixels per inch divided by the scale it is placed at; each panel averages the image down to that
# many pixels across the printed width, shown at the same printed size.
INK, DIM = "#16143C", "#6B6F86"
N = 360
yy, xx = (np.mgrid[0:N, 0:N] + 0.5) / N
rng = np.random.default_rng(7)
img = np.zeros((N, N))
for cx, cy, r, a in rng.uniform([0, 0, 0.02, 0.4], [1, 1, 0.07, 1.0], (26, 4)):
    img += a * np.exp(-((xx - cx) ** 2 + (yy - cy) ** 2) / (2 * r * r))
img += 0.25 * (np.sin(70 * xx + 20 * yy) > 0.6)
img = np.clip(img / img.max(), 0, 1)
green = np.array([40, 200, 90.0]); dark = np.array([10, 14, 30.0])

def at(px):
    k = N // px
    small = img[: px * k, : px * k].reshape(px, k, px, k).mean((1, 3))
    rgb = dark + (green - dark) * small[..., None]
    return rgb.astype(np.uint8)

CM = 0.5
with sx.doc("bg-place-ppi", 640, 200):
    for i, ppi in enumerate((600, 300, 150, 75)):
        px = round(ppi * CM / 2.54)
        x = 24 + i * 152
        sx.image(at(px), x, 14, 128, 128, name=f"ppi{ppi}")
        sx.text(f"{ppi} ppi", x + 64, 166, 13, INK, anchor="center")
        sx.text(f"{px} pixels across", x + 64, 186, 13, DIM, anchor="center")
