import numpy as np
from splinx import draw as sx

# How much an opacity mask of each colour lets through: Splinx takes the mask's luminance on its stored sRGB
# values, Y = 0.2126 R + 0.7152 G + 0.0722 B. Top, the mask colour; below, an orange square seen through it.
# Pure green lets 72 % through, pure blue only 7 %.
INK, DIM = "#16143C", "#6B6F86"
COLS = [("white", (1, 1, 1)), ("yellow", (1, 1, 0)), ("green", (0, 1, 0)), ("grey 50 %", (0.5, 0.5, 0.5)),
        ("red", (1, 0, 0)), ("magenta", (1, 0, 1)), ("blue", (0, 0, 1)), ("black", (0, 0, 0))]
K = np.array([0.2126, 0.7152, 0.0722])

with sx.doc("bg-mask-luminance", 640, 200):
    for i, (name, c) in enumerate(COLS):
        x = 18 + i * 78
        hexc = "#%02X%02X%02X" % tuple(round(v * 255) for v in c)
        sx.rect(x, 14, 56, 40, fill=hexc, stroke=DIM, width=0.6)
        y = float(np.dot(K, c))
        sx.rect(x, 66, 56, 56, fill=None, stroke="#D9DCE8", width=0.6)
        if y > 0:
            sx.rect(x, 66, 56, 56, fill="#E8590C", stroke=None, opacity=y * 100)
        sx.text(name, x + 28, 146, 13, INK, anchor="center")
        sx.text(f"{round(y * 100)} %", x + 28, 166, 13, DIM, anchor="center")
