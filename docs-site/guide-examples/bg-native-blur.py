import os
import tempfile

import numpy as np

from splinx import draw as sx
from splinx.anim import frames, keys

# A disc eased across the page (smooth ease, 1 s, 24 fps), rendered natively with a half-open shutter. (a) Three of
# the frames: speeding up, at full speed (most moments, the longest streak) and slowing down.
# (b) The moments each frame averaged, from the engine's report, against the disc's speed: one per pixel it travels
# while the shutter is open, none extra while it rests.
INK, DIM, BLUE, ORANGE, GRID = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C", "#E7E9F4"


def ppm(path):
    data = open(path, "rb").read()
    head = data.split(b"\n", 3)
    w, h = map(int, head[1].split())
    return np.frombuffer(head[3], dtype=np.uint8).reshape(h, w, 3)


tmp = tempfile.mkdtemp()
with sx.doc("blur-src", 240, 60, out=tmp):
    s = sx.session()
    disc = s.ex("shape.ellipse", x=10, y=20, width=20, height=20, appearance={"fill": "#3B5BDB", "stroke": None})["id"]
    keys.key(disc, "x", 0.25, 0, ease="smooth")
    keys.key(disc, "x", 1.25, 200)
    keys.settings(duration=1.5, fps=24)
    r = frames.render_frames(os.path.join(tmp, "f"), format="ppm", scale=2, motion_blur=0.5, blur_samples=32)
    xs = [s.ex("anim.valueAt", id=disc, prop="x", t=k / 24) for k in range(len(r["blurSamples"]))]
m = r["blurSamples"]
speed = [abs(xs[k] - xs[k - 1]) * 24 if k else 0.0 for k in range(len(xs))]   # pt per second

with sx.doc("bg-native-blur", 700, 300):
    sx.text("(a)", 20, 24, 13, INK)
    for row, k in enumerate((9, 18, 27)):
        y = 44 + 70 * row
        sx.image(ppm(os.path.join(tmp, "f", f"f-{k + 1:05d}.ppm")), 40, y, 240, 60, smooth=True)
        sx.rect(40, y, 240, 60, fill=None, stroke=GRID, width=0.8)
        sx.text(f"frame {k}: {m[k]} moment{'s' if m[k] > 1 else ''}", 290, y + 34, 10, DIM)
    sx.text("(b)", 400, 24, 13, INK)
    ox, oy, w, h = 430, 50, 240, 190
    sx.poly([(ox, oy), (ox, oy + h), (ox + w, oy + h)], stroke=DIM, width=1)
    top = max(m)
    for v in (0, top // 2, top):
        y = oy + h - v / top * h
        sx.line(ox, y, ox + w, y, stroke=GRID, width=0.6)
        sx.text(f"{v}", ox - 6, y + 3, 9, DIM, anchor="right")
    bw = w / len(m)
    for k, v in enumerate(m):
        sx.rect(ox + k * bw + 0.5, oy + h - v / top * h, bw - 1, v / top * h, fill=BLUE, stroke=None)
    vmax = max(speed) or 1
    sx.poly([(ox + (k + 0.5) * bw, oy + h - sp / vmax * h) for k, sp in enumerate(speed)], stroke=ORANGE, width=1.6)
    sx.text("moments per frame (blue), speed (orange)", ox + w / 2, oy + h + 22, 10, DIM, anchor="center")
    sx.text("frames at 24 fps", ox + w / 2, oy + h + 38, 10, DIM, anchor="center")
