import numpy as np
from splinx import draw as sx

# An opacity mask computed as Splinx computes it per pixel: the mask's luminance times its coverage, plus,
# without Clip, the uncovered share (1 - alpha), so the area outside the mask shows; Invert Mask takes one
# minus that. The mask here is a disc filled with a white-to-black radial gradient, over striped artwork.
INK, DIM = "#16143C", "#6B6F86"
N = 150
yy, xx = (np.mgrid[0:N, 0:N] + 0.5) / N
art = np.where((((xx + yy) * 9).astype(int) % 2)[..., None] == 0, np.array([59, 91, 219]), np.array([232, 89, 12])).astype(float)
r = np.hypot(xx - 0.5, yy - 0.5) / 0.38
alpha = np.clip((1 - r) * N * 0.38, 0, 1)        # the disc's coverage, anti-aliased
lum = np.clip(1 - r, 0, 1)                         # white in the centre, black at the rim
paper = np.array([255, 255, 255.0])

def show(m):
    m = np.clip(m, 0, 1)[..., None]
    return (art * m + paper * (1 - m)).astype(np.uint8)

def ring(cx, cy, rad):
    a = np.linspace(0, 2 * np.pi, 72, endpoint=False)
    return [(cx + rad * np.cos(t), cy + rad * np.sin(t)) for t in a]

panels = [("no Clip", lum * alpha + (1 - alpha)), ("Clip", lum * alpha), ("Invert Mask", 1 - (lum * alpha + (1 - alpha)))]
with sx.doc("bg-mask-clip", 640, 215):
    for k, (name, m) in enumerate(panels):
        x = 30 + k * 210
        sx.image(show(m), x, 14, N, N, name=f"mask{k}", smooth=True)
        sx.rect(x, 14, N, N, fill=None, stroke=DIM, width=0.6)
        sx.poly(ring(x + N / 2, 14 + N / 2, 0.38 * N), closed=True, fill=None, stroke=INK, width=0.8, dash=[3, 3])
        sx.text(name, x + N / 2, 14 + N + 26, 13, INK, anchor="center")
