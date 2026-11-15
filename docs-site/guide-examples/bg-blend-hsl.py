import numpy as np
from splinx import draw as sx

# The four non-separable modes with Splinx's formulas (luminance 0.3 R + 0.59 G + 0.11 B, SetLum and SetSat
# with clipping): a solid orange source over a backdrop that runs from blue to cream across and from dark
# to light downwards. Color keeps the backdrop's lightness and takes the orange's hue and saturation, so the
# shading survives; Luminosity does the opposite.
INK, DIM = "#16143C", "#6B6F86"
H, W = 90, 120
u = np.linspace(0, 1, W)[None, :, None]
v = np.linspace(0.25, 1, H)[:, None, None]
blue, cream = np.array([59, 91, 219]) / 255, np.array([253, 240, 231]) / 255
back = ((1 - u) * blue + u * cream) * v
src = np.broadcast_to(np.array([232, 89, 12]) / 255, back.shape)
K = np.array([0.3, 0.59, 0.11])

lum = lambda c: (c * K).sum(-1, keepdims=True)

def clip(c):
    l, n, x = lum(c), c.min(-1, keepdims=True), c.max(-1, keepdims=True)
    c = np.where(n < 0, l + (c - l) * l / np.maximum(l - n, 1e-9), c)
    c = np.where(x > 1, l + (c - l) * (1 - l) / np.maximum(x - l, 1e-9), c)
    return c

set_lum = lambda c, l: clip(c + (l - lum(c)))
sat = lambda c: c.max(-1, keepdims=True) - c.min(-1, keepdims=True)

def set_sat(c, s):
    n, x = c.min(-1, keepdims=True), c.max(-1, keepdims=True)
    return np.where(x > n, (c - n) * s / np.maximum(x - n, 1e-9), 0.0)

modes = [("backdrop", back), ("Hue", set_lum(set_sat(src, sat(back)), lum(back))),
         ("Saturation", set_lum(set_sat(back, sat(src)), lum(back))),
         ("Color", set_lum(src, lum(back))), ("Luminosity", set_lum(back, lum(src)))]

with sx.doc("bg-blend-hsl", 660, 150):
    for i, (name, img) in enumerate(modes):
        x = 14 + i * 130
        arr = (np.clip(img, 0, 1) * 255).astype(np.uint8)
        sx.image(arr, x, 14, W, H, name=f"hsl{i}", smooth=True)
        sx.text(name, x + W / 2, 14 + H + 24, 13, INK if i else DIM, anchor="center")
