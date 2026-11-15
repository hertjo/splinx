import colorsys
import numpy as np
from splinx import draw as sx

# The Color Guide's variation grid for a triad, with Splinx's formulas: 4 steps on each side, Amount 50,
# so the outermost step goes 50 % of the way (10 % + 80 % × Amount). Tints and shades mix towards white
# and black; warm and cool towards a fixed orange and blue (0.6 of the reach); vivid and muted scale the
# HSB saturation.
INK, DIM = "#16143C", "#6B6F86"
BASE = (229.0, 0.73, 0.86)
STEPS, REACH = 4, 0.1 + 0.8 * 0.5

def rgb(h, s, v):
    return np.array(colorsys.hsv_to_rgb((h % 360) / 360, s, v))

def hx(c):
    c = np.clip(c, 0, 1)
    return "#%02X%02X%02X" % tuple(round(x * 255) for x in c)

def variation(c, kind, step):
    f = min(abs(step) / STEPS, 1.0) * REACH
    if step == 0:
        return c
    if kind == "tints":
        t = np.ones(3) if step > 0 else np.zeros(3)
        return c + (t - c) * f
    if kind == "warm":
        t = np.array([1.0, 0.55, 0.1]) if step > 0 else np.array([0.2, 0.45, 1.0])
        return c + (t - c) * f * 0.6
    h, s, v = colorsys.rgb_to_hsv(*c)
    s2 = s + (1 - s) * f if step > 0 else s * (1 - f)
    return np.array(colorsys.hsv_to_rgb(h, s2, v))

triad = [rgb(BASE[0] + t, BASE[1], BASE[2]) for t in (0, 120, 240)]
rows = [(c, "tints") for c in triad] + [(triad[0], "warm"), (triad[0], "vivid")]
labels = ["shades … tints"] * 3 + ["cool … warm", "muted … vivid"]

with sx.doc("bg-harmony-guide", 600, 268):
    S, G = 34, 4
    x0 = 30
    for r, ((c, kind), lab) in enumerate(zip(rows, labels)):
        y = 14 + r * (S + G) + (34 if r >= 3 else 0)
        for k, step in enumerate(range(-STEPS, STEPS + 1)):
            x = x0 + k * (S + G)
            sx.rect(x, y, S, S, fill=hx(variation(c, kind, step)), stroke=INK if step == 0 else None, width=1.6)
        sx.text(lab, x0 + 9 * (S + G) + 14, y + S / 2 + 5, 13, DIM)
    sx.text("the three triad colours, each with its shades and tints", x0, 14 + 3 * (S + G) + 14, 13, DIM)
    sx.text("the base colour's other two variations", x0, 14 + 5 * (S + G) + 34 + 16, 13, DIM)
