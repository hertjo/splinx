import numpy as np
from splinx import draw as sx

# The four bevel profiles exactly as Bevel builds them (round and cove in 8 facets, as the 3D panel asks), each the
# corner of an extrusion cut through: the wall on the left, the cap on top. The profile runs from the wall (0, 0) to
# the cap (1, 1) in fractions of the bevel's width (into the art) and height (along the depth).
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"

def quarter(n, cove):
    t = np.linspace(0, np.pi / 2, n + 1)
    return np.stack([np.sin(t), 1 - np.cos(t)], 1) if cove else np.stack([1 - np.cos(t), np.sin(t)], 1)

profiles = [("classic", np.array([[0, 0], [1, 1]])), ("round", quarter(8, False)), ("cove", quarter(8, True)),
            ("steps", np.array([[0, 0], [0, 0.5], [0.5, 0.5], [0.5, 1], [1, 1]]))]
S = 84  # width and height of the bevel, drawn

with sx.doc("bg-solid-bevels", 640, 214):
    for k, (name, prof) in enumerate(profiles):
        x0, y0 = 40 + 152 * k, 150  # the wall's outer edge at the bevel's start
        # the cross-section: wall (x = x0, below), bevel, cap (y = y0 - S, to the right)
        pts = [(x0, y0 + 30)] + [(x0 + S * p[0], y0 - S * p[1]) for p in prof] + [(x0 + S + 30, y0 - S), (x0 + S + 30, y0 + 30)]
        sx.poly(pts, closed=True, fill="#EEF1FB", stroke=None)
        sx.poly([(x0, y0 + 30)] + [(x0 + S * p[0], y0 - S * p[1]) for p in prof] + [(x0 + S + 30, y0 - S)], stroke=BLUE, width=1.6)
        for p in prof:
            sx.circle(x0 + S * p[0], y0 - S * p[1], 2.2, fill=ORANGE, stroke=None)
        sx.rect(x0, y0 - S, S, S, fill=None, stroke="#C9CCD8", width=0.7, dash=[2, 2])  # lint-ok: the bevel's box
        sx.text(name, x0 + S / 2, y0 + 52, 13, INK, anchor="center")
