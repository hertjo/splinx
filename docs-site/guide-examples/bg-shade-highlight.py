import numpy as np
from splinx import draw as sx

# The vector shading formula on a ball, pixel by pixel, with the 3D panel's default light (angle 130, height 45,
# ambient 50 %, highlight 60 %) and three settings of Highlight Size. The exponent s = 4 + 400 (1 - size)^2 + 40 (1 - size)
# grows as the size shrinks, so the highlight gets smaller and sharper; the diffuse part is the same in all three.
INK, DIM = "#16143C", "#6B6F86"
base = np.array([59, 91, 219]) / 255
a, h = np.radians(130), np.radians(45)
l = np.array([np.cos(h) * np.cos(a), -np.cos(h) * np.sin(a), np.sin(h)])
v = np.array([0.0, 0.0, 1.0])
hv = (l + v) / np.linalg.norm(l + v)
amb, k_s, N = 0.5, 0.6, 220

def ball(size):
    s = 4 + 400 * (1 - size) ** 2 + 40 * (1 - size)
    g = (np.arange(N) + 0.5) / N * 2 - 1
    X, Y = np.meshgrid(g, g)
    r2 = X ** 2 + Y ** 2
    Z = np.sqrt(np.clip(1 - r2, 0, 1))
    n = np.stack([X, Y, Z], -1)
    ndl = np.clip(n @ l, 0, None)
    spec = np.where(ndl > 0, k_s * np.clip(n @ hv, 0, None) ** s, 0)
    c = np.clip(base * (amb + (1 - amb) * np.minimum(ndl, 1))[..., None] + spec[..., None], 0, 1)
    img = np.zeros((N, N, 4), np.uint8)
    img[..., :3] = (c * 255).astype(np.uint8)
    img[..., 3] = np.where(r2 <= 1, 255, 0)
    return img, s

with sx.doc("bg-shade-highlight", 640, 230):
    for k, size in enumerate([0.9, 0.6, 0.3]):
        img, s = ball(size)
        cx = 110 + 210 * k
        sx.image(img, cx - 70, 14, 140, 140, name=f"ball{k}", smooth=True)
        sx.text(f"Highlight Size {round(size * 100)} %", cx, 180, 15, INK, anchor="center")
        sx.tex(f"$s = {s:.0f}$", cx, 204, 15, DIM, anchor="center")
