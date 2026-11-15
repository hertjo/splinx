import math
from splinx import draw as sx

# A small circle on the surface and what the layout's Jacobian J turns it into: a circle (angles kept),
# an ellipse of the same area (areas kept) or a general ellipse with semi-axes sigma_1 and sigma_2.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"

def ellipse(cx, cy, a, b, turn, **look):
    c, s = math.cos(turn), math.sin(turn)
    pts = [(cx + a * math.cos(u) * c - b * math.sin(u) * s, cy + a * math.cos(u) * s + b * math.sin(u) * c)
           for u in [2 * math.pi * k / 96 for k in range(96)]]
    return sx.poly(pts, closed=True, **look)

with sx.doc("bg-uv-distortion", 640, 210):
    ellipse(70, 95, 34, 34, 0, fill="#EEF1FB", stroke=BLUE, width=1.4)
    sx.tex(r"$\sigma_1 = \sigma_2 = 1$", 70, 175, 14, INK, anchor="center")
    sx.text("on the surface", 70, 195, 13, DIM, anchor="center")
    sx.arrow((122, 95), (172, 95), col=INK, w=1.0)
    sx.tex("$J$", 147, 84, 14, INK, anchor="center")
    cases = [(250, 46, 46, 0.0, r"$\sigma_1 = \sigma_2$", "angles kept"),
             (395, 62, 19, 0.35, r"$\sigma_1 \sigma_2 = 1$", "areas kept"),
             (545, 58, 30, -0.5, r"$\sigma_1 \neq \sigma_2$", "general")]
    for cx, a, b, turn, formula, label in cases:
        ellipse(cx, 95, a, b, turn, fill="#FDF0E7", stroke=ORANGE, width=1.4)
        c, s = math.cos(turn), math.sin(turn)
        sx.line(cx, 95, cx + a * c, 95 + a * s, stroke=INK, width=0.9)
        sx.line(cx, 95, cx - b * s, 95 + b * c, stroke=INK, width=0.9, dash=[3, 2])
        sx.tex(formula, cx, 175, 14, INK, anchor="center")
        sx.text(label, cx, 195, 13, DIM, anchor="center")
    # the semi-axes of the general case, named
    c, s = math.cos(-0.5), math.sin(-0.5)
    sx.tex(r"$\sigma_1$", 545 + 30 * c - 8, 95 + 30 * s - 10, 13, INK)
    sx.tex(r"$\sigma_2$", 545 - 15 * s + 5, 95 + 15 * c + 3, 13, INK)
