import colorsys
import numpy as np
from splinx import draw as sx

# Twelve hues at full HSB saturation and brightness, and their CIE L* lightness computed as Splinx
# computes it (sRGB to linear light, to XYZ adapted to D50, to Lab). HSB calls them all equally bright;
# L*, which is built to follow perceived lightness, ranges from about 30 for blue to about 97 for yellow.
INK, DIM, BLUE = "#16143C", "#6B6F86", "#3B5BDB"
M = np.array([[0.4360747, 0.3850649, 0.1430804], [0.2225045, 0.7168786, 0.0606169], [0.0139322, 0.0971045, 0.7141733]])

def L_star(rgb):
    lin = np.where(rgb <= 0.04045, rgb / 12.92, ((rgb + 0.055) / 1.055) ** 2.4)
    y = (M @ lin)[1]
    f = np.cbrt(y) if y > 216 / 24389 else (24389 / 27 * y + 16) / 116
    return 116 * f - 16

with sx.doc("bg-lab-lightness", 640, 230):
    x0, base, H = 40, 180, 140
    W = 46
    sx.line(x0 - 6, base, x0 + 12 * W, base, stroke=DIM, width=0.8)
    for v in (25, 50, 75, 100):
        y = base - H * v / 100
        sx.line(x0 - 6, y, x0 + 12 * W, y, stroke="#E3E5EE", width=0.6)
        sx.text(str(v), x0 - 12, y + 4, 13, DIM, anchor="right")
    for i in range(12):
        h = i * 30
        rgb = np.array(colorsys.hsv_to_rgb(h / 360, 1, 1))
        L = L_star(rgb)
        col = "#%02X%02X%02X" % tuple(round(c * 255) for c in rgb)
        x = x0 + i * W + 8
        sx.rect(x, base - H * L / 100, W - 16, H * L / 100, fill=col, stroke=None)
        sx.text(f"{h}°", x + (W - 16) / 2, base + 18, 13, DIM, anchor="center")
    sx.tex("$L^{*}$", x0 - 34, base - H - 10, 14, INK)
    sx.text("hue, at full saturation and brightness", x0 + 6 * W, base + 40, 13, DIM, anchor="center")
