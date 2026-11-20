import os
import tempfile

import numpy as np

from splinx import draw as sx
from splinx.client import Session

# A wave of 240 dots, each with its own phase in an expression, rendered natively (anim.renderFrames, ppm) at 2x on
# 1 to 8 threads; the frames per second are measured here, on the machine that built this page.
INK, DIM, BLUE, PALE = "#16143C", "#6B6F86", "#3B5BDB", "#D9D7E2"
COLS, ROWS, W, H = 24, 10, 480, 200
tmp = tempfile.mkdtemp()
s = Session()
try:
    s.ex("file.new", width=W, height=H)
    for j in range(ROWS):
        for i in range(COLS):
            d = s.ex("shape.ellipse", x=20 + 19 * i - 5, y=30 + 15 * j - 5, width=10, height=10,
                     appearance={"fill": BLUE, "stroke": None})["id"]
            s.queue("anim.setExpression", ids=[d], prop="y", expr=f"8 * sin(tau * (t / 2 - {i / COLS + j / 40:.4f}))")
    s.flush()
    s.ex("anim.settings", duration=2, fps=30, loop=True)
    strip = s.ex("anim.renderFrames", dir=os.path.join(tmp, "strip"), format="ppm", scale=1, to=0.5, fps=6)
    # PNG frames: encoding is part of the work, as for an export of frames
    runs = []
    for th in (1, 2, 3, 4, 6, 8):
        r = s.ex("anim.renderFrames", dir=os.path.join(tmp, f"t{th}"), format="png", scale=2, threads=th)
        runs.append((th, r["fps"]))
finally:
    s.close()


def ppm(path):
    data = open(path, "rb").read()
    head = data.split(b"\n", 3)
    w, h = map(int, head[1].split())
    return np.frombuffer(head[3], np.uint8).reshape(h, w, 3)


with sx.doc("bg-native-threads", 700, 300):
    # (a) four of the frames
    sx.text("(a)", 20, 26, 13, INK)
    for k in range(4):
        img = ppm(os.path.join(tmp, "strip", f"f-{k + 1:05d}.ppm"))
        x, y = 40, 40 + 62 * k
        sx.image(img, x, y, 144, 60, smooth=True)
        sx.rect(x, y, 144, 60, fill=None, stroke=PALE, width=0.8)
        sx.text(f"{k / 6:.2f} s", x + 152, y + 30, 11, DIM, valign="middle")
    # (b) frames per second against threads, and perfect scaling from one thread (dashed)
    X0, X1, Y0, Y1 = 330, 670, 40, 250
    top = max(f for _, f in runs) * 1.15
    X = lambda th: X0 + (th - 1) / 7 * (X1 - X0)
    Y = lambda f: Y1 - f / top * (Y1 - Y0)
    sx.text("(b)", X0 - 50, 26, 13, INK)
    sx.text("frames rendered per second", X0, 26, 12, DIM)
    sx.line(X0, Y1, X1, Y1, stroke=INK, width=0.9)
    sx.line(X0, Y1, X0, Y0, stroke=INK, width=0.9)
    for th in (1, 2, 4, 6, 8):
        sx.line(X(th), Y1, X(th), Y1 + 4, stroke=INK, width=0.9)
        sx.text(str(th), X(th), Y1 + 18, 11, DIM, anchor="center")
    sx.text("threads", (X0 + X1) / 2, Y1 + 38, 12, DIM, anchor="center")
    step = 10 ** int(np.floor(np.log10(top / 3)))
    step = step * (5 if top / step > 15 else 2 if top / step > 6 else 1)
    v = 0.0
    while v < top:
        sx.line(X0 - 4, Y(v), X0, Y(v), stroke=INK, width=0.9)
        sx.text(f"{v:g}", X0 - 8, Y(v), 11, DIM, anchor="right", valign="middle")
        v += step
    one = runs[0][1]
    ideal = [(X(th), Y(one * th)) for th in np.linspace(1, min(8, top / one), 50)]
    sx.poly(ideal, stroke=DIM, width=1, dash=[4, 3])
    sx.poly([(X(th), Y(f)) for th, f in runs], stroke=BLUE, width=1.8)
    for th, f in runs:
        sx.circle(X(th), Y(f), 3.2, fill=BLUE, stroke=None)
