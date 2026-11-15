import numpy as np
from splinx import draw as sx

# The same grid of content through four Warp envelopes at a bend of 50 %, using Splinx's own warp formulas
# (doc/src/live.rs, warp_point): each maps the content box, scaled to the square from -1 to 1, to a new position.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
B = 0.5


def warp(style, x, y):
    t = (y + 1) / 2
    par = 1 - x * x
    if style == "Arc":
        sweep = abs(B) * np.pi
        r0 = 2 / sweep
        a = x / r0
        r = r0 - y
        return r * np.sin(a), r0 - r * np.cos(a)
    if style == "Flag":
        return x, y + 0.5 * B * np.sin(np.pi * x)
    if style == "Fisheye":
        r2 = x * x + y * y
        s = np.where(r2 < 1, 1 + 0.5 * B * (1 - r2), 1.0)
        return x * s, y * s
    if style == "Twist":
        r = np.sqrt(x * x + y * y)
        a = -B * np.pi * 0.5 * np.maximum(1 - r / np.sqrt(2), 0)
        return x * np.cos(a) - y * np.sin(a), x * np.sin(a) + y * np.cos(a)


HW, HH = 36, 26
with sx.doc("bg-envelope-warps", 640, 150):
    for k, style in enumerate(["none", "Arc", "Flag", "Fisheye", "Twist"]):
        c = np.array([64 + 128 * k, 60.0])
        f = (lambda x, y: (x, y)) if style == "none" else (lambda x, y, s=style: warp(s, x, y))
        lines = []
        for gx in np.linspace(-1, 1, 7):
            y = np.linspace(-1, 1, 60)
            lines.append(np.c_[f(np.full_like(y, gx), y)])
        for gy in np.linspace(-1, 1, 5):
            x = np.linspace(-1, 1, 80)
            lines.append(np.c_[f(x, np.full_like(x, gy))])
        for L in lines:
            sx.poly(c + L * (HW, HH), stroke=BLUE, width=0.9, fill=None)
        sx.text("content" if style == "none" else style, c[0], 138, 13, DIM, anchor="center")
