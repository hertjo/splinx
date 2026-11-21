import os
import tempfile

import numpy as np
from splinx import draw as sx
from splinx.anim import frames, keys, rig

# A layered landscape filmed by the document camera: hills 2000 pt behind the page, trees 500 pt behind, a path on
# the page, a title attached. The camera pans right and zooms in; the engine renders the frames.
INK, DIM, FAINT, BLUE, ORANGE, GREEN = "#16143C", "#6B6F86", "#C9CCDA", "#4757D6", "#C4701F", "#3E8E5A"
TIMES = [0.0, 0.67, 1.33, 2.0]
tmp = tempfile.mkdtemp()
with sx.doc("camera-scene", 320, 180, out=tmp):
    hills = sx.poly([(0, 120), (60, 70), (120, 110), (190, 60), (260, 105), (320, 75), (320, 180), (0, 180)],
                    closed=True, fill="#D7DBF3", stroke=None)
    trees = [sx.poly([(x, 140), (x + 9, 110), (x + 18, 140)], closed=True, fill=GREEN, stroke=None) for x in range(10, 320, 34)]
    ground = sx.rect(0, 150, 320, 30, fill="#F3E6D6", stroke=None)
    marks = [sx.circle(x, 162, 4, fill=ORANGE, stroke=None) for x in range(20, 320, 40)]
    title = sx.session().ex("text.create", x=10, y=24, text="Valley tour", size=16)["id"]
    keys.settings(duration=2, fps=30)
    rig.camera_key(0, ease="smooth")
    rig.camera_key(2, x=220, y=120, zoom=1.6)
    rig.camera_depth(hills, depth=2000)
    rig.camera_depth(trees, depth=500)
    rig.camera_depth(title, attached=True)
    for i, t in enumerate(TIMES):
        frames.render_frames(os.path.join(tmp, str(i)), format="ppm", fps=1, start=t, end=t, scale=2)


def ppm(path):
    head = open(path, "rb").read().split(b"\n", 3)
    w, h = map(int, head[1].split())
    return np.frombuffer(head[3], np.uint8).reshape(h, w, 3)


with sx.doc("bg-document-camera", 760, 470):
    sx.text("a", 20, 24, 14, INK, weight="bold")
    for i, t in enumerate(TIMES):
        x = 40 + 180 * i
        sx.image(ppm(os.path.join(tmp, str(i), "f-00001.ppm")), x, 40, 160, 90, smooth=True)
        sx.rect(x, 40, 160, 90, fill=None, stroke=FAINT, width=0.6)
        sx.text(f"{t:.2f} s", x + 80, 148, 9, DIM, anchor="center")
    # b: the share of a pan an object at depth d moves
    sx.text("b", 20, 188, 14, INK, weight="bold")
    F = 1000.0
    P = sx.Plot(90, 210, 560, 200, (0, 4000), (0, 2.1))
    P.frame(xt=[(v, f"${v:g}$") for v in (0, 1000, 2000, 3000, 4000)], yt=[(v, f"${v:g}$") for v in (0, 0.5, 1, 1.5, 2)],
            xl="depth $d$ (pt)", yl=r"pan share $F/(F/z + d)$", size=9)
    ds = np.linspace(0, 4000, 200)
    for z, col, lab in ((1, BLUE, "zoom 1"), (2, ORANGE, "zoom 2")):
        P.line(ds, F / (F / z + ds), col, 1.6)
        dl = 150 if z == 2 else 1300
        sx.text(lab, float(P.X(dl)) + 8, float(P.Y(F / (F / z + dl))) + (-8 if z == 2 else 16), 9, col, bg="#FFFFFF")
    for d, lab in ((500, "trees"), (2000, "hills")):
        sx.line(float(P.X(d)), float(P.Y(0)), float(P.X(d)), float(P.Y(2.0)), stroke=FAINT, width=0.8, dash=[3, 2])
        sx.text(lab, float(P.X(d)) + 4, float(P.Y(1.95)), 9, DIM, bg="#FFFFFF")
