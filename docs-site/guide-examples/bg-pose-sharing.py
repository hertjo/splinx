import os
import tempfile

import numpy as np

from splinx import draw as sx
from splinx.client import Session

# 24 cards that each fade and slide in during their own half second, one every 0.25 s, then hold; 8 s at 15 fps.
# (a) four frames, rendered natively. (b) per frame: how many objects changed since the frame before (the engine's
# anim.boundsAt and anim.valueAt), and which frames the export wrote without drawing (their files equal the frame
# before, byte for byte).
INK, DIM, BLUE, ORANGE, PALE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C", "#E7E9F4"
N, FPS, T = 24, 15, 8.0
tmp = tempfile.mkdtemp()
s = Session()
try:
    s.ex("file.new", width=480, height=160)
    ids = []
    for k in range(N):
        x, y = 16 + (k % 8) * 58, 16 + (k // 8) * 46
        c = s.ex("shape.rectangle", x=x, y=y, width=50, height=36, radius=5, appearance={"fill": PALE, "stroke": BLUE, "width": 1.2})["id"]
        t0 = 0.25 * k
        s.queue("anim.setKey", ids=[c], prop="opacity", t=t0, value=0, ease="out")
        s.queue("anim.setKey", ids=[c], prop="opacity", t=t0 + 0.5, value=100)
        s.queue("anim.setKey", ids=[c], prop="y", t=t0, value=10, ease="out")
        s.queue("anim.setKey", ids=[c], prop="y", t=t0 + 0.5, value=0)
        ids.append(c)
    s.flush()
    s.ex("anim.settings", duration=T, fps=FPS, loop=False)
    r = s.ex("anim.renderFrames", dir=os.path.join(tmp, "f"), format="ppm", scale=1)
    n = r["frames"]
    times = [k / FPS for k in range(n)]
    state = {}
    for i in ids:
        pend = [(s.queue("anim.valueAt", id=i, prop="opacity", t=t), s.queue("anim.valueAt", id=i, prop="y", t=t)) for t in times]
        s.flush()
        state[i] = [(a.result, b.result) for a, b in pend]
finally:
    s.close()

changed = [0] + [sum(1 for i in ids if state[i][k] != state[i][k - 1]) for k in range(1, n)]
frames = [open(os.path.join(tmp, "f", f"f-{k + 1:05d}.ppm"), "rb").read() for k in range(n)]
repeat = [False] + [frames[k] == frames[k - 1] for k in range(1, n)]
assert sum(not x for x in repeat) == r["drawn"], (sum(not x for x in repeat), r)


def ppm(b):
    head = b.split(b"\n", 3)
    w, h = map(int, head[1].split())
    return np.frombuffer(head[3], np.uint8).reshape(h, w, 3)


with sx.doc("bg-pose-sharing", 700, 345):
    sx.text("(a)", 20, 24, 13, INK)
    for j, k in enumerate((15, 45, 75, 105)):
        x = 40 + 160 * j
        sx.image(ppm(frames[k]), x, 36, 150, 50, smooth=True)
        sx.rect(x, 36, 150, 50, fill=None, stroke="#D9D7E2", width=0.8)
        sx.text(f"{k / FPS:.0f} s", x + 75, 100, 10, DIM, anchor="center")
    sx.text("(b)", 20, 136, 13, INK)
    X0, X1, Y0, Y1 = 60, 680, 150, 290
    X = lambda k: X0 + (X1 - X0) * k / (n - 1)
    Y = lambda v: Y1 - (Y1 - Y0) * v / N
    sx.line(X0, Y1, X1, Y1, stroke=INK, width=0.8)
    sx.line(X0, Y1, X0, Y0, stroke=INK, width=0.8)
    for v in (6, 12, 24):
        sx.text(str(v), X0 - 6, Y(v), 10, DIM, anchor="right", valign="middle")
    sx.text("objects changed since the frame before (of 24)", X0 + 6, Y0 - 4, 10, DIM)
    for s_ in range(0, 9, 2):
        sx.text(f"{s_} s", X(s_ * FPS), Y1 + 14, 10, DIM, anchor="center")
    sx.poly([(X(k), Y(c)) for k, c in enumerate(changed)], stroke=BLUE, width=1.6)
    for k in range(n):
        sx.rect(X(k) - 1.4, Y1 + 22, 2.8, 8, fill=PALE if repeat[k] else ORANGE, stroke=None)
    drawn = sum(not x for x in repeat)
    sx.text(f"frames drawn: {drawn} of {n} (orange); the rest are the frame before, written again", X0, Y1 + 46, 10, DIM)
