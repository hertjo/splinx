# Examples for splinx.anim.rig. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is
# shown.

# %% parent
from splinx import draw as sx
from splinx.anim import keys, rig

# a moon that follows a planet that follows a turning pivot: the moon's path over one year, traced by the engine
with sx.doc("rig-parent", 300, 240):
    sx.circle(150, 120, 14, fill="#E8590C", stroke=None)
    planet = sx.circle(230, 120, 8, fill="#3B5BDB", stroke=None)
    moon = sx.circle(252, 120, 3.5, fill="#16143C", stroke=None)
    year = rig.null(150, 120, children=[planet])
    month = rig.null(230, 120, children=[moon])
    rig.parent(month, year)                                   # the moon's pivot travels with the planet
    keys.expression(year, "rotation", "90 * t")               # a year is 4 s
    keys.expression(month, "rotation", "1080 * t")            # twelve months in it
    path = [tuple(rig.bounds_at(moon, k / 100)["center"]) for k in range(401)]
    sx.poly(path, stroke="#16143C", width=0.8, opacity=45)

# %% null
from splinx import draw as sx
from splinx.anim import keys, rig

# a lid on a hinge: a null at the hinge turns 30° a second and the lid's tip follows it; the engine traces the tip
with sx.doc("rig-null", 260, 200):
    sx.rect(40, 170, 180, 14, fill="#E7E9F4", stroke=None)                 # the box
    tip = sx.circle(200, 170, 3, fill="#3B5BDB", stroke=None)
    hinge = rig.null(60, 170, name="Hinge", children=[tip])
    keys.expression(hinge, "rotation", "30 * t")
    arc = [tuple(rig.bounds_at(tip, k / 50)["center"]) for k in range(101)]   # 0 to 2 s
    sx.poly(arc, stroke="#3B5BDB", width=1, dash=[3, 2])
    for t, o in ((0, 100), (1, 55), (2, 30)):
        x, y = rig.bounds_at(tip, t)["center"]
        sx.line(60, 170, x, y, stroke="#3B5BDB", width=5, opacity=o)          # the lid at 0, 1 and 2 s
        sx.text(f"{t} s", x + 8, y - 4, 9, "#6C6A8E")
    sx.circle(60, 170, 4, fill="#16143C", stroke=None)                      # the hinge

# %% bounds_at
from splinx import draw as sx
from splinx.anim import keys, rig

sx.session().ex("file.new", width=200, height=200)
dot = sx.circle(150, 100, 5, fill="#3B5BDB")
pivot = rig.null(100, 100, children=[dot])
keys.expression(pivot, "rotation", "90 * t")
print(rig.bounds_at(dot, 1))                                  # a quarter turn later: centre (100, 50)

# %% follow
from splinx import draw as sx
from splinx.anim import frames, keys, rig

# an arrow sent round a closed loop, turning with it, twice in four seconds; the loop is then squashed and the
# arrow keeps to the new shape, because the follow is live
with sx.doc("rig-follow", 280, 180):
    loop = sx.circle(140, 90, 60, fill=None, stroke="#C9CDE4", width=2)
    arrow = sx.session().ex("path.create", d="M 210 90 L 193 83 L 193 97 Z",      # drawn facing right
                            appearance={"fill": "#E8590C", "stroke": None})["id"]
    rig.follow(arrow, loop, 0, 4, orient=True)
    keys.key(arrow, "along", 4, 200)                     # twice round
    sx.session().ex("select.set", ids=[loop.id])
    sx.session().ex("object.scale", sx=160, sy=70)        # the loop squashed into an ellipse
    keys.settings(duration=4, loop=True)
    print(frames.export("follow.mp4", scale=2))

# %% unfollow
from splinx import draw as sx
from splinx.anim import rig

sx.session().ex("file.new", width=200, height=100)
dot = sx.circle(20, 50, 5, fill="#3B5BDB")
line = sx.poly([(20, 50), (180, 50)], stroke="#C9CDE4")
rig.follow(dot, line, 0, 2)
print(rig.bounds_at(dot, 1)["center"], rig.unfollow(dot), rig.bounds_at(dot, 1)["center"])   # on the line, then back

# %% anchor
from splinx import draw as sx
from splinx.anim import keys, rig

INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
sx.session().ex("file.new", width=100, height=100)
bars = []
for k, at in enumerate(("center", "bottom")):                  # the same bar, anchored two ways
    bar = sx.rect(20, 20, 30, 120, fill=None, stroke=None)
    print(rig.anchor(bar, at=at))
    keys.key(bar, "scaleY", 0, 0.3)
    keys.key(bar, "scaleY", 1, 1.0)
    bars.append((at, [rig.bounds_at(bar, t) for t in (0, 0.5, 1)]))

with sx.doc("rig-anchor", 520, 200):                           # as the engine poses them at 0, 0.5 and 1 s
    for k, (at, poses) in enumerate(bars):
        x0 = 20 + 260 * k
        sx.line(x0, 140, x0 + 220, 140, stroke="#D9D7E2", width=0.8)          # the bars' base at rest
        for i, b in enumerate(poses):
            sx.rect(x0 + 20 + 70 * i, b["y"], 30, b["height"], fill=BLUE, stroke=None, opacity=45 + 27 * i)
        sx.text(f"anchored at its {'centre' if at == 'center' else at}", x0 + 110, 170, 10, INK, anchor="center")

# %% camera_key
import os
import tempfile

import numpy as np
from splinx import draw as sx
from splinx.anim import frames, keys, rig

tmp = tempfile.mkdtemp()
with sx.doc("camera-key", 200, 120, out=tmp):
    for k, col in enumerate(("#4757D6", "#C4701F", "#3E8E5A")):
        sx.rect(20 + 60 * k, 40, 40, 40, fill=col, stroke=None)
    keys.settings(duration=2)
    rig.camera_key(0, ease="smooth")
    print(rig.camera_key(2, x=160, y=60, zoom=2))       # {'t': 2, 'center': [160, 60], 'zoom': 2, 'rotation': 0}
    frames.render_frames(os.path.join(tmp, "f"), format="ppm", fps=1.5, scale=2)


def ppm(path):
    head = open(path, "rb").read().split(b"\n", 3)
    w, h = map(int, head[1].split())
    return np.frombuffer(head[3], np.uint8).reshape(h, w, 3)


with sx.doc("anim-rig-camera-key", 560, 120):                # the rendered frames: the camera pushes in on the green square
    for k in range(4):
        sx.image(ppm(os.path.join(tmp, "f", f"f-{k + 1:05d}.ppm")), 10 + 137 * k, 10, 130, 78, smooth=True)
        sx.rect(10 + 137 * k, 10, 130, 78, fill=None, stroke="#D9DBE6", width=0.6)
        sx.text(f"{k / 1.5:.2f} s", 75 + 137 * k, 104, 9, "#6B6F86", anchor="center")

# %% camera_fit  [no picture]
from splinx import draw as sx
from splinx.anim import rig

with sx.doc("camera-fit", 400, 200):
    box = sx.rect(300, 100, 50, 50, fill="#4757D6", stroke=None)
    print(rig.camera_fit(box, 1, margin=0.1))           # {'t': 1, 'center': [325.0, 125.0], 'zoom': 3.2}

# %% camera_depth  [no picture]
from splinx import draw as sx
from splinx.anim import rig

with sx.doc("camera-depth", 400, 200):
    back = sx.rect(0, 0, 400, 200, fill="#EEF0FB", stroke=None)
    print(rig.camera_depth(back, depth=2000))           # {'set': 1}: it moves a third as far when the camera pans

# %% camera_at  [no picture]
from splinx import draw as sx
from splinx.anim import rig

with sx.doc("camera-at", 400, 200):
    rig.camera_key(0)
    rig.camera_key(2, x=300, y=100, zoom=2)
    print(rig.camera_at(1)["zoom"])                     # the zoom half way, as the keys ease it

# %% camera_remove  [no picture]
from splinx import draw as sx
from splinx.anim import rig

with sx.doc("camera-remove", 400, 200):
    rig.camera_key(0)
    print(rig.camera_remove())                          # {'removed': True}
