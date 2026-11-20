import os
import tempfile

import numpy as np

from splinx import draw as sx
from splinx.client import Session

# (a) Four instances of a 1 s clip, their clip time against document time from the engine (anim.clip.timeAt).
# (b) Three looping instances of one pulse, started 1/3 s apart, rendered natively at four moments.
INK, DIM, BLUE, ORANGE, GREEN, PLUM, PALE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C", "#2F9E44", "#8A6AA8", "#E7E9F4"
CLOCKS = [("offset 0.5 s", {"offset": 0.5}, BLUE, None),
          ("rate 2, loop", {"rate": 2, "loop": True}, ORANGE, [5, 3]),
          ("rate −1, loop", {"rate": -1, "loop": True}, GREEN, [1.5, 2.5]),
          ("remapped", {"remap": [[0, 0], [0.6, 0.6], [1.6, 0.85], [2.4, 0.85], [3, 1]]}, PLUM, None)]
T, N = 3.0, 240
tmp = tempfile.mkdtemp()
s = Session()
try:
    s.ex("file.new", width=240, height=80)
    dot = s.ex("shape.ellipse", x=32, y=32, width=16, height=16, appearance={"fill": BLUE, "stroke": None})["id"]
    s.ex("anim.setKey", ids=[dot], prop="scale", t=0, value=1, ease="out")
    s.ex("anim.setKey", ids=[dot], prop="scale", t=1, value=4)
    s.ex("anim.setKey", ids=[dot], prop="opacity", t=0, value=100, ease="linear")
    s.ex("anim.setKey", ids=[dot], prop="opacity", t=1, value=0)
    s.ex("anim.settings", duration=1, fps=12)
    first = s.ex("anim.clip.make", ids=[dot], name="Pulse")["id"]
    curves = []
    for _, clock, _, _ in CLOCKS:
        inst = s.ex("symbol.place", name="Pulse", x=200, y=40)["id"]
        s.ex("anim.clip.clock", ids=[inst], **clock)
        pend = [s.queue("anim.clip.timeAt", id=inst, t=T * k / N) for k in range(N + 1)]
        s.flush()
        curves.append([p.result["time"] for p in pend])
        s.ex("select.set", ids=[inst])
        s.ex("edit.clear")                       # (b) shows the ripple only
    s.ex("anim.clip.clock", ids=[first], loop=True)
    for k, x in ((1, 120), (2, 200)):
        inst = s.ex("symbol.place", name="Pulse", x=x, y=40)["id"]
        s.ex("anim.clip.clock", ids=[inst], offset=k / 3, loop=True)
    s.ex("anim.settings", duration=2, fps=12)
    s.ex("anim.renderFrames", dir=os.path.join(tmp, "f"), format="ppm", scale=1, fps=6, to=1.5)
finally:
    s.close()


def ppm(path):
    head = open(path, "rb").read().split(b"\n", 3)
    w, h = map(int, head[1].split())
    return np.frombuffer(head[3], np.uint8).reshape(h, w, 3)


with sx.doc("bg-clip-clocks", 700, 330):
    sx.text("(a)", 20, 24, 13, INK)
    X0, X1, Y0, Y1 = 60, 400, 40, 230
    X = lambda t: X0 + (X1 - X0) * t / T
    Y = lambda v: Y1 - (Y1 - Y0) * v
    sx.line(X0, Y1, X1, Y1, stroke=INK, width=0.8)
    sx.line(X0, Y1, X0, Y0, stroke=INK, width=0.8)
    for v in (0.5, 1):
        sx.text(f"{v:g}", X0 - 6, Y(v), 10, DIM, anchor="right", valign="middle")
    for t in range(4):
        sx.text(f"{t} s", X(t), Y1 + 14, 10, DIM, anchor="center")
    sx.text("clip time (s)", X0 + 6, Y0 - 6, 10, DIM)
    for (name, _, col, dash), ys in zip(CLOCKS, curves):
        pts = [(X(T * k / N), Y(v)) for k, v in enumerate(ys)]
        # break the line where a loop jumps back
        seg = [pts[0]]
        for a, b in zip(pts, pts[1:]):
            if abs(a[1] - b[1]) > 40:
                sx.poly(seg, stroke=col, width=1.6, dash=dash)
                seg = []
            seg.append(b)
        sx.poly(seg, stroke=col, width=1.6, dash=dash)
    for i, (name, _, col, dash) in enumerate(CLOCKS):
        y = 262 + 16 * i
        sx.line(X0, y, X0 + 24, y, stroke=col, width=1.6, dash=dash)
        sx.text(name, X0 + 30, y, 10, INK, valign="middle")
    sx.text("(b)", 430, 24, 13, INK)
    for j, k in enumerate((1, 3, 5, 7)):
        y = 40 + 68 * j
        sx.image(ppm(os.path.join(tmp, "f", f"f-{k + 1:05d}.ppm")), 460, y, 210, 70, smooth=True)
        sx.text(f"{k / 6:.2f} s", 452, y + 35, 10, DIM, anchor="right", valign="middle")
