import colorsys
import numpy as np
from splinx import draw as sx

# Four harmony rules from one base colour, with Splinx's turns: each colour is the base turned round the
# HSB hue circle by a fixed angle, at the base's saturation and brightness. The ring shows the hues at
# full saturation and brightness; the spokes point at the rule's colours, the base drawn larger.
INK, DIM = "#16143C", "#6B6F86"
BASE = (229.0, 0.73, 0.86)  # #3B5BDB
RULES = [("Complementary", [0, 180]), ("Split Complementary", [0, 150, 210]),
         ("Triad", [0, 120, 240]), ("Compound", [0, 40, 160, 200])]

def hexc(h, s, v):
    r, g, b = colorsys.hsv_to_rgb((h % 360) / 360, s, v)
    return "#%02X%02X%02X" % (round(r * 255), round(g * 255), round(b * 255))

def pt(cx, cy, r, deg):
    a = np.radians(deg)
    return (cx + r * np.cos(a), cy - r * np.sin(a))

with sx.doc("bg-harmony-wheel", 680, 230):
    R0, R1 = 52, 64
    for k, (name, turns) in enumerate(RULES):
        cx, cy = 85 + k * 170, 92
        for i in range(72):
            a0, a1 = i * 5, (i + 1) * 5
            sx.poly([pt(cx, cy, R0, a0), pt(cx, cy, R1, a0), pt(cx, cy, R1, a1), pt(cx, cy, R0, a1)],
                    closed=True, fill=hexc(a0 + 2.5, 1, 1), stroke=None)
        for j, t in enumerate(turns):
            h = BASE[0] + t
            col = hexc(h, BASE[1], BASE[2])
            tip = pt(cx, cy, R0 - 9, h)
            sx.line(cx, cy, tip[0], tip[1], stroke=INK, width=1.0)
            c = pt(cx, cy, (R0 + R1) / 2, h)
            r = 9 if j == 0 else 7
            sx.poly([pt(c[0], c[1], r, a) for a in range(0, 360, 15)], closed=True, fill=col, stroke=INK, width=1.4)
        sx.dot(cx, cy, 2.2, col=INK)
        sx.text(name, cx, 186, 14, INK, anchor="center")
        sx.text(" · ".join(f"{t}°" for t in turns[1:]), cx, 206, 14, DIM, anchor="center")
