import numpy as np
from splinx import draw as sx

# A small latitude-longitude environment (a bright sky, a dark ground and a small sun) and 300 shadow-ray directions
# drawn two ways: evenly over the sphere (left) and by the ray tracer's tables, in proportion to brightness times
# sin(theta) (right). Few even directions find the sun; the weighted ones find it a third of the time.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
w, h = 64, 32
y = (np.arange(h) + 0.5) / h * np.pi
L = np.where(y[:, None] < np.pi / 2, 1.0 + 0.5 * np.cos(y)[:, None], 0.15) * np.ones((1, w))
SUN = (40, 9)
L[SUN[1], SUN[0]] = 400.0

# the tables: running totals of brightness x sin(theta), row by row and within each row (as Environment::new)
weight = L * np.sin(y)[:, None] + 1e-12
cols = np.cumsum(weight, 1)
rows = np.cumsum(cols[:, -1])
n = 300
rng = np.random.default_rng(3)
a, b = rng.random(n), rng.random(n)
ys = np.minimum(np.searchsorted(rows, a * rows[-1]), h - 1)
xs = np.array([min(np.searchsorted(cols[r], bb * cols[r, -1]), w - 1) for r, bb in zip(ys, b)])
fx, fy = rng.random(n), rng.random(n)
imp_u, imp_v = (xs + fx) / w, (ys + fy) / h
even_u, even_v = rng.random(n), np.arccos(1 - 2 * rng.random(n)) / np.pi

def img():
    t = np.clip(L / 1.6, 0, 1)
    sky = np.array([238, 241, 251.0]) * 0 + 1
    rgb = np.stack([60 + 175 * t, 75 + 170 * t, 110 + 140 * t], -1)
    rgb[SUN[1], SUN[0]] = (255, 236, 160)
    return rgb.astype(np.uint8)

PW, PH = 280, 140
with sx.doc("bg-rt-environment", 640, 214):
    for k, (u, v, name) in enumerate([(even_u, even_v, "evenly over the sphere"), (imp_u, imp_v, "in proportion to the light")]):
        x0, y0 = 26 + 312 * k, 16
        sx.image(img(), x0, y0, PW, PH, name=f"env{k}")
        hits = int(np.sum((np.floor(u * w) == SUN[0]) & (np.floor(v * h) == SUN[1])))
        for uu, vv in zip(u, v):
            sx.circle(x0 + uu * PW, y0 + vv * PH, 1.6, fill=ORANGE, stroke=None)
        sx.text(name, x0 + PW / 2, y0 + PH + 22, 13, INK, anchor="center")
        sx.text(f"{hits} of {n} find the sun", x0 + PW / 2, y0 + PH + 42, 13, DIM, anchor="center")
