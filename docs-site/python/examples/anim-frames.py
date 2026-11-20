# Examples for splinx.anim.frames. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is
# shown.

# %% render_frames
import os
import tempfile

import numpy as np
from splinx import draw as sx
from splinx.anim import frames, keys

tmp = tempfile.mkdtemp()
with sx.doc("orbit", 200, 120, out=tmp):
    sx.circle(100, 60, 46, fill=None, stroke="#D9D7E2", width=1)
    dot = sx.circle(100, 60, 9, fill="#3B5BDB", stroke=None)
    keys.expression(dot, "x", "46 * cos(tau * t / 2)")      # once round the ring every 2 s
    keys.expression(dot, "y", "-46 * sin(tau * t / 2)")
    keys.settings(duration=2, loop=True)
    r = frames.render_frames(os.path.join(tmp, "f"), format="ppm", fps=3)   # 6 frames, a third of a second apart
    print(r["frames"], "frames rendered at", r["fps"], "frames/s")


def ppm(path):
    head = open(path, "rb").read().split(b"\n", 3)
    w, h = map(int, head[1].split())
    return np.frombuffer(head[3], np.uint8).reshape(h, w, 3)


with sx.doc("render-frames", 640, 120):                     # the frames side by side, as written
    for k in range(6):
        sx.image(ppm(os.path.join(tmp, "f", f"f-{k + 1:05d}.ppm")), 10 + 105 * k, 10, 100, 60, smooth=True)
        sx.text(f"f-{k + 1:05d}  ·  {k / 3:.2f} s", 60 + 105 * k, 90, 8, "#6C6A8E", anchor="center")

# %% export
import math

from splinx import draw as sx
from splinx.anim import frames, keys

with sx.doc("lissajous", 320, 180):
    path = [(160 + 110 * math.sin(3 * math.tau * k / 300), 90 + 60 * math.sin(2 * math.tau * k / 300)) for k in range(300)]
    sx.poly(path, closed=True, stroke="#E7E9F4", width=1.2)            # the curve it will trace
    tail = [sx.circle(160, 90, 6 - 0.8 * k, fill="#3B5BDB", stroke=None, opacity=80 - 10 * k) for k in range(1, 7)]
    dot = sx.circle(160, 90, 7, fill="#16143C", stroke=None)
    keys.expression(dot, "x", "110 * sin(3 * tau * t / 6)")             # a 3 : 2 Lissajous figure every 6 s
    keys.expression(dot, "y", "60 * sin(2 * tau * t / 6)")
    for k, d in enumerate(tail, 1):                                      # each tail dot: where the dot was
        keys.expression(d, "x", f"propAt({dot.id}, 'x', t - {0.06 * k:.2f})")
        keys.expression(d, "y", f"propAt({dot.id}, 'y', t - {0.06 * k:.2f})")
    keys.settings(duration=6, loop=True)
    print(frames.export("lissajous.mp4", scale=2))                       # the video below

# %% lottie
from splinx import draw as sx
from splinx.anim import frames, keys

# a dot on an orbit, written as Lottie: the expressions become keys checked against every frame
sx.session().ex("file.new", width=320, height=180)
dot = sx.circle(160, 90, 8, fill="#3B5BDB", stroke=None)
keys.expression(dot, "x", "100 * cos(tau * t / 4)")
keys.expression(dot, "y", "50 * sin(tau * t / 4)")
keys.settings(duration=4, loop=True)
print(frames.lottie("orbit.json"))       # {path, bytes, layers, keyed, frameByFrame, precomps, frames}
