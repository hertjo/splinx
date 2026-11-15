import numpy as np
from splinx import draw as sx

# A disc and a thin slanted bar rasterised to a coarse grid, the two ways a raster export can draw edges. Coverage
# is computed by sampling each pixel 16 x 16 times. "None" paints a pixel when the shape covers at least half of
# it; "Art" paints every pixel with the share of it the shape covers. The exact outlines are drawn over both.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
NX, NY, PX = 22, 14, 11.0           # grid, and the size of one pixel in the figure
DISC = (6.5, 7.0, 4.6)               # centre and radius, in pixels
BAR = ((12.0, 12.5), (20.5, 1.5), 0.9)   # from, to, half thickness

def inside(x, y):
    cx, cy, r = DISC
    a = (x - cx) ** 2 + (y - cy) ** 2 <= r * r
    (x0, y0), (x1, y1), h = BAR
    d = np.array([x1 - x0, y1 - y0])
    L = np.hypot(*d)
    u = ((x - x0) * d[0] + (y - y0) * d[1]) / L
    v = (-(x - x0) * d[1] + (y - y0) * d[0]) / L
    return a | ((u >= 0) & (u <= L) & (np.abs(v) <= h))

s = (np.arange(16) + 0.5) / 16
cov = np.zeros((NY, NX))
for j in range(NY):
    for i in range(NX):
        X, Y = np.meshgrid(i + s, j + s)
        cov[j, i] = inside(X, Y).mean()

def picture(c):
    v = (255 - c * (255 - np.array([22, 20, 60]))).astype(np.uint8)
    return np.dstack([v[..., 0], v[..., 1], v[..., 2]]) if v.ndim == 3 else v

def rgb(c):
    ink = np.array([22, 20, 60], float)
    return (255 - c[..., None] * (255 - ink)).round().astype(np.uint8)

def panel(x0, img, label):
    sx.image(rgb(img), x0, 20, NX * PX, NY * PX, name=label)
    for i in range(NX + 1):
        sx.line(x0 + i * PX, 20, x0 + i * PX, 20 + NY * PX, stroke="#E3E6F0", width=0.5)  # lint-ok: pixel grid over the image
    for j in range(NY + 1):
        sx.line(x0, 20 + j * PX, x0 + NX * PX, 20 + j * PX, stroke="#E3E6F0", width=0.5)  # lint-ok: pixel grid over the image
    cx, cy, r = DISC
    t = np.linspace(0, 2 * np.pi, 120)
    sx.poly([(x0 + PX * (cx + r * np.cos(a)), 20 + PX * (cy + r * np.sin(a))) for a in t], closed=True, fill=None, stroke=ORANGE, width=1.0)  # lint-ok: exact outline over the pixels
    (bx0, by0), (bx1, by1), h = BAR
    d = np.array([bx1 - bx0, by1 - by0]); d /= np.hypot(*d); n = np.array([-d[1], d[0]]) * h
    q = [np.array([bx0, by0]) + n, np.array([bx1, by1]) + n, np.array([bx1, by1]) - n, np.array([bx0, by0]) - n]
    sx.poly([(x0 + PX * p[0], 20 + PX * p[1]) for p in q], closed=True, fill=None, stroke=ORANGE, width=1.0)  # lint-ok: exact outline over the pixels
    sx.text(label, x0 + NX * PX / 2, 20 + NY * PX + 26, 13, DIM, anchor="center")

with sx.doc("bg-export-antialias", 640, 210):
    panel(12, (cov >= 0.5).astype(float), "None: painted where at least half covered")
    panel(12 + NX * PX + 20, cov, "Art: painted by the share covered")
