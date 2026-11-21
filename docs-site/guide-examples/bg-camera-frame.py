import os
import tempfile

import numpy as np
from PIL import Image
from splinx import draw as sx
from splinx.anim import frames, keys, space

# A camera move keyed by framing three times (camera.frame), and what the engine makes of it: three rendered
# frames, and the camera's zoom and target x evaluated over time (anim.valueAt).
INK, DIM, FAINT, BLUE, ORANGE = "#16143C", "#6B6F86", "#C9CCDA", "#4757D6", "#C4701F"
KEYS = [(0.0, "whole scene"), (1.5, "middle block"), (3.0, "right block")]
T = 3.5

tmp = tempfile.mkdtemp()
with sx.doc("tour", 480, 270, out=tmp):
    s = sx.session()
    blocks = [sx.rect(90 + 110 * k, 110, 70, 70, fill=c, stroke=None) for k, c in enumerate(["#3B5BDB", "#E8590C", "#2F9E44"])]
    for b in blocks:
        s.ex("effect.apply", effect="threeD.extrude", ids=[b.id], params={"depth": 50})
    stage = space.scene(blocks, tilt=50, turn=20)
    space.frame(stage, t=0)
    space.frame(blocks[1], t=1.5)
    space.frame(blocks[2], t=3, margin=0.15)
    keys.settings(duration=T, fps=30)
    shots = []
    for t, _ in KEYS:
        d = os.path.join(tmp, f"f{t}")
        frames.render_frames(d, format="png", start=t, end=t, scale=1)
        shots.append(os.path.join(d, "f-00001.png"))
    ts = np.linspace(0, T, 141)
    zoom = [s.ex("anim.valueAt", id=stage, prop="effect:threeD.scene:zoom", t=t) for t in ts]
    tx = [s.ex("anim.valueAt", id=stage, prop="effect:threeD.scene:targetX", t=t) for t in ts]

with sx.doc("bg-camera-frame", 760, 470):
    # ---- a: three frames ----
    sx.text("a", 20, 24, 14, INK, weight="bold")
    FW, FH, GAP = 224, 126, 14
    for k, ((t, what), path) in enumerate(zip(KEYS, shots)):
        x = 40 + k * (FW + GAP)
        sx.image(np.asarray(Image.open(path).convert("RGB")), x, 40, FW, FH, smooth=True)
        sx.rect(x, 40, FW, FH, fill=None, stroke=FAINT, width=0.7)
        sx.text(f"{t:g} s · {what}", x + FW / 2, 40 + FH + 16, 10, DIM, anchor="center")

    # ---- b: zoom and target x over time ----
    sx.text("b", 20, 232, 14, INK, weight="bold")
    X0, X1 = 90, 700
    X = lambda t: X0 + (X1 - X0) * t / T
    def plot(vals, y0, h, col, label, unit):
        lo, hi = min(vals), max(vals)
        Y = lambda v: y0 + h - h * (v - lo) / max(hi - lo, 1e-9)
        sx.line(X0, y0 + h, X1, y0 + h, stroke=FAINT, width=0.7)
        sx.polyline([(X(t), Y(v)) for t, v in zip(ts, vals)], stroke=col, width=1.6)
        for t, _ in KEYS:
            v = vals[int(round(t / T * (len(ts) - 1)))]
            sx.dot(X(t), Y(v), 3.2, col=col)
        sx.text(label, X0 - 10, y0 + h / 2 + 4, 10, col, anchor="right")
        sx.text(f"{hi:.0f}{unit}", X1 + 8, Y(hi) + 4, 9, DIM)
        sx.text(f"{lo:.0f}{unit}", X1 + 8, Y(lo) + 4, 9, DIM)
    plot(zoom, 250, 70, BLUE, "zoom", " %")
    plot(tx, 345, 70, ORANGE, "target x", " pt")
    for t in np.arange(0, T + 1e-9, 0.5):
        sx.line(X(t), 415, X(t), 420, stroke=DIM, width=0.7)
        sx.text(f"{t:.1f} s", X(t), 435, 9, DIM, anchor="center")
