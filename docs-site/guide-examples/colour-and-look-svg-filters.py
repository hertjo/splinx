import numpy as np
from splinx import draw as sx

# Every default SVG filter (Effect › SVG Filters) on the same star, in the order the menu lists them.
INK, DIM, BLUE = "#16143C", "#6B6F86", "#3B5BDB"
NAMES = ["Soft Blur", "Strong Blur", "Drop Shadow", "Hard Shadow", "Inner Shadow", "Glow", "Neon", "Outline", "Bevel",
         "Emboss", "Rough Edges", "Ripple", "Grain", "Grayscale", "Sepia", "Posterize", "Invert", "Hue Shift"]
COLS, CW, RH = 6, 116, 124


def star(cx, cy, r1, r2, n=5):
    t = -np.pi / 2 + np.arange(2 * n) * np.pi / n
    r = np.where(np.arange(2 * n) % 2 == 0, r1, r2)
    return np.c_[cx + r * np.cos(t), cy + r * np.sin(t)]


with sx.doc("colour-and-look-svg-filters", COLS * CW + 20, 3 * RH + 10):
    for i, name in enumerate(NAMES):
        cx, top = 10 + (i % COLS) * CW + CW / 2, 10 + (i // COLS) * RH
        sx.poly(star(cx, top + 48, 38, 17), closed=True, fill=BLUE, stroke=None, effects=[sx.svg_filter(name)])
        sx.text(name, cx, top + 108, 12, INK, anchor="center")
