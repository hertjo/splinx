import re
import numpy as np
from splinx import draw as sx
from splinx.plaintext import textw, _layout

# What two OpenType decisions do to real text. Left: a column of numbers in Inter with its default proportional
# figures and with tabular figures (tnum), right-aligned. Right: "office" in
# Source Sans 3, each glyph in alternating colours: untracked, the font's ff ligature makes one glyph of two
# letters; tracked, Splinx turns ligatures off and every letter is its own glyph.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
NUMS = ["1,111.11", "80.08", "7,407.40", "19.99"]
S = 20.0

def flatten(d):
    out, poly, cur = [], [], None
    toks = re.findall(r"[MCZ]|-?[\d.]+", d)
    i = 0
    while i < len(toks):
        t = toks[i]
        if t == "M":
            if poly:
                out.append(poly)
            cur = np.array([float(toks[i + 1]), float(toks[i + 2])])
            poly, i = [cur], i + 3
        elif t == "C":
            P = [cur] + [np.array([float(toks[i + 1 + 2 * j]), float(toks[i + 2 + 2 * j])]) for j in range(3)]
            for u in np.linspace(0, 1, 6)[1:]:
                poly.append((1 - u) ** 3 * P[0] + 3 * (1 - u) ** 2 * u * P[1] + 3 * (1 - u) * u ** 2 * P[2] + u ** 3 * P[3])
            cur, i = P[3], i + 7
        else:
            i += 1
    if poly:
        out.append(poly)
    return out

with sx.doc("bg-otf-features", 640, 230):
    pitch = textw("0", S, features=["tnum"])
    for right, feats, label in [(150, None, "proportional"), (300, ["tnum"], "tabular (tnum)")]:
        for i, n in enumerate(NUMS):
            sx.text(n, right, 70 + 28 * i, S, INK, anchor="right", features=feats)
        sx.text(label, right - 4 * pitch, 190, 13, DIM, anchor="center")
    for y, tr, label in [(90, 0, "tracking 0: ff is one glyph"), (160, 200, "tracking 200: six glyphs")]:
        glyphs = _layout("office", "Source Sans 3", "Regular", tr, None)["paths"]
        k = 34 / 10.0
        for gi, (d, _) in enumerate(glyphs):
            sx.multi([[(400 + k * q[0], y + k * q[1]) for q in p] for p in flatten(d)], closed=True,
                     fill=BLUE if gi % 2 else INK, stroke=None)
        sx.text(label, 400, y + 26, 13, DIM)
