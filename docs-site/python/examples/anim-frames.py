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

# %% soundtrack
import os
import tempfile

import numpy as np
from splinx import draw as sx
from splinx.anim import frames, keys
from splinx.draw import session

tmp = tempfile.mkdtemp()
cues = [("whoosh", 0.2), ("chime", 1.2)]
with sx.doc("cues", 200, 120, out=tmp):                     # a document with two sound effects
    dot = sx.circle(40, 60, 8, fill="#3B5BDB", stroke=None)
    keys.key(dot, "x", 0, 0)
    keys.key(dot, "x", 1.2, 120)
    keys.settings(duration=3)
    for name, t in cues:
        session().ex("narration.effect.add", sound=f"builtin:{name}", start=t)
    r = frames.soundtrack(os.path.join(tmp, "mix.wav"))
    print(r["effects"], "effects,", r["seconds"], "s,", r["loudness"], "LUFS, peak", r["peak"], "dBFS")

raw = open(os.path.join(tmp, "mix.wav"), "rb").read()
x = np.frombuffer(raw[raw.index(b"data") + 8:], "<f4")[::2]   # the left channel, 48 kHz
peaks = np.abs(x[: len(x) // 480 * 480]).reshape(-1, 480).max(1)  # every 10 ms

with sx.doc("soundtrack", 640, 150):                         # the WAV as written: its peaks, the effects' places
    for k, p in enumerate(peaks):
        h = 50 * (p / peaks.max()) ** 0.6
        sx.line(20 + 2 * k, 70 - h, 20 + 2 * k, 70 + h, stroke="#3B5BDB", width=2)
    for name, t in cues:
        sx.line(20 + 200 * t, 14, 20 + 200 * t, 124, stroke="#C4701F", width=1, dash=[3, 2])
        sx.text(f"{name} at {t} s", 24 + 200 * t, 14, 9, "#C4701F", valign="top")
    for s in range(4):
        sx.text(f"{s} s", 20 + 200 * s, 140, 8, "#6C6A8E", anchor="center")

# %% onion
import os
import tempfile

import numpy as np
from PIL import Image
from splinx import draw as sx
from splinx.anim import frames, keys

tmp = tempfile.mkdtemp()
with sx.doc("throw", 300, 130, out=tmp):
    ball = sx.circle(20, 110, 8, fill="#16143C", stroke=None)
    for t, x, y in [(0, 0, 0), (0.8, 130, -85), (1.6, 260, 0)]:
        keys.key(ball, "x", t, x, ease="smooth")
        keys.key(ball, "y", t, y, ease="smooth")
    keys.settings(duration=1.6)
    for i, t in enumerate((0.3, 0.8)):
        r = frames.onion(os.path.join(tmp, f"o{i}.png"), t=t, before=3, after=3, scale=2)
        print(r["width"], r["height"], r["ghosts"])         # 600 260 6

with sx.doc("onion", 640, 160):                             # the two pictures, as written
    for i, t in enumerate((0.3, 0.8)):
        img = np.asarray(Image.open(os.path.join(tmp, f"o{i}.png")).convert("RGB"))
        sx.rect(10 + 320 * i, 10, 300, 130, radius=5, fill="#FFFFFF", stroke="#C9CCDA", width=0.8)
        sx.image(img, 10 + 320 * i, 10, 300, 130, smooth=True)
        sx.text(f"{t:g} s", 160 + 320 * i, 154, 9, "#62667E", anchor="center")

# %% queue_add  [no picture]
import tempfile

from splinx import draw as sx
from splinx.anim import frames, keys

with sx.doc("queue-add", 320, 180):
    card = sx.rect(40, 60, 240, 60, fill="#3B5BDB", stroke=None)
    keys.key(card, "x", 0, -120)
    keys.key(card, "x", 1, 0)
    q = frames.queue_add("1080p", tempfile.mkdtemp() + "/card")
    pr = q["settings"]["params"]
    print(q["preset"], q["settings"]["command"], pr["width"], pr["height"])   # 1080p anim.export 1920 1080
    frames.queue_remove(all=True)

# %% queue  [no picture]
import tempfile

from splinx import draw as sx
from splinx.anim import frames, keys

with sx.doc("queue-list", 320, 180):
    card = sx.rect(40, 60, 240, 60, fill="#3B5BDB", stroke=None)
    keys.key(card, "x", 0, -120)
    keys.key(card, "x", 1, 0)
    out = tempfile.mkdtemp()
    frames.queue_add("gif", out + "/card")
    frames.queue_add("lottie", out + "/card")
    print([(i["preset"], i["status"]) for i in frames.queue()["items"]])   # [('gif', 'waiting'), ('lottie', 'waiting')]
    frames.queue_remove(all=True)

# %% queue_remove  [no picture]
import tempfile

from splinx import draw as sx
from splinx.anim import frames, keys

with sx.doc("queue-remove", 320, 180):
    card = sx.rect(40, 60, 240, 60, fill="#3B5BDB", stroke=None)
    keys.key(card, "x", 0, -120)
    keys.key(card, "x", 1, 0)
    frames.queue_add("gif", tempfile.mkdtemp() + "/card")
    print(frames.queue_remove(all=True)["removed"])   # 1

# %% queue_run  [no picture]
import tempfile

from splinx import draw as sx
from splinx.anim import frames, keys

with sx.doc("queue-run", 320, 180):
    card = sx.rect(40, 60, 240, 60, fill="#3B5BDB", stroke=None)
    keys.key(card, "x", 0, -120)
    keys.key(card, "x", 1, 0)
    out = tempfile.mkdtemp()
    frames.queue_add("lottie", out + "/card")
    frames.queue_add("gif", out + "/card")
    r = frames.queue_run()
    print(r["rendered"], r["failed"], [i["status"] for i in r["items"]])   # 2 0 ['done', 'done']

# %% queue_cancel  [no picture]
import tempfile
import time

from splinx import draw as sx
from splinx.anim import frames, keys

with sx.doc("queue-cancel", 320, 180):
    card = sx.rect(40, 60, 240, 60, fill="#3B5BDB", stroke=None)
    keys.key(card, "x", 0, -120)
    keys.key(card, "x", 30, 0)
    frames.queue_add("4k", tempfile.mkdtemp() + "/card")
    frames.queue_run(background=True)                       # returns at once; the app keeps working
    r = frames.queue_cancel()
    while frames.queue().get("running"):                    # the frame being drawn finishes first
        time.sleep(0.05)
    print(r["cancelled"], frames.queue()["items"][0]["status"])   # 1 cancelled
    frames.queue_remove(all=True)

# %% render_presets  [no picture]
from splinx.anim import frames

for p in frames.render_presets()[:4]:
    print(p["name"], p["format"], p["width"], p["height"])   # 1080p mp4 1920 1080 …

# %% save_render_preset  [no picture]
from splinx.anim import frames

print(frames.save_render_preset("Review720", "mp4", width=1280, height=720)["name"])   # Review720
