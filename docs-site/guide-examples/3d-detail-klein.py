import numpy as np
from splinx import draw as sx

INK, DIM = "#16143C", "#6B6F86"


def klein(n=108, m=48):
    """A Klein bottle: n rings of m points, the last ring joined to the first the other way round."""
    i, j = np.mgrid[0:n, 0:m]
    u, v = 2 * np.pi * i / n, 2 * np.pi * j / m
    r = 2 - np.cos(u)
    x = 3 * np.cos(u) * (1 + np.sin(u)) + np.where(u < np.pi, r * np.cos(v) * np.cos(u), -r * np.cos(v))
    y = 8 * np.sin(u) + np.where(u < np.pi, r * np.cos(v) * np.sin(u), 0)
    V = np.stack((x, y, r * np.sin(v)), -1).reshape(-1, 3)
    at = i * m + j
    on = np.roll(at, -1, 0)
    on[-1] = (m // 2 - j[0]) % m
    a, b, c, d = at.ravel(), np.roll(at, -1, 1).ravel(), on.ravel(), np.roll(on, -1, 1).ravel()
    w = np.clip(0.5 + 0.06 * V[:, 1:2], 0, 1)
    return V, np.vstack([np.c_[a, b, c], np.c_[b, d, c]]), (1 - w) * [24, 58, 148] + w * [78, 210, 206]


with sx.doc("3d-detail-klein", 640, 460):
    bottle = sx.model(klein(), 40, 30, 330, 400, turn=(32, 19, -10), material="metal", roughness=21,
                      render="raytraced", lights="studio", ambient=48, samples=96)
    bottle.detail(at=(128, 300), rect=(420, 70, 180, 180), zoom=5, stroke=INK, width=1.4, label_size=14)
    sx.text("Local mesh", 420, 60, 14, INK)
    sx.text("10,368 faces", 420, 274, 13, DIM)
