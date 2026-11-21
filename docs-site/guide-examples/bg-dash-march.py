import os
import tempfile

import numpy as np
from PIL import Image
from splinx import draw as sx
from splinx.anim import frames, keys

# A dashed cable (8 pt dash, 4 pt gap) whose dash offset is keyed linearly from 0 to −24 pt over a two-second loop:
# four frames rendered by the engine, and the offset over the loop (anim.valueAt) with the same offset modulo the
# period.
INK, DIM, FAINT, BLUE, ORANGE = "#16143C", "#6B6F86", "#C9CCDA", "#4757D6", "#C4701F"
T, P, TIMES = 2.0, 12.0, [0.0, 0.25, 0.5, 0.75, 1.0, 1.25]

tmp = tempfile.mkdtemp()
with sx.doc("cable", 220, 24, out=tmp):
    s = sx.session()
    cable = s.ex("shape.line", x1=10, y1=12, x2=210, y2=12, appearance={"fill": None, "stroke": "#4757D6", "width": 4})["id"]
    s.ex("stroke.set", ids=[cable], dash=[8, 4], cap="butt")
    keys.key(cable, "dashOffset", 0, 0, ease="linear")
    keys.key(cable, "dashOffset", T, -24)
    keys.settings(duration=T, fps=30, loop=True)
    shots = []
    for t in TIMES:
        d = os.path.join(tmp, f"f{t}")
        frames.render_frames(d, format="png", start=t, end=t, scale=3)
        shots.append(np.asarray(Image.open(os.path.join(d, "f-00001.png")).convert("RGB")))
    ts = np.linspace(0, T, 121)
    off = [keys.value_at(cable, "dashOffset", t) for t in ts]

with sx.doc("bg-dash-march", 760, 360):
    sx.text("a", 20, 26, 14, INK, weight="bold")
    for k, (t, img) in enumerate(zip(TIMES, shots)):
        y = 40 + 46 * k
        sx.image(img, 70, y, 330, 36, smooth=True)
        sx.text(f"{t:.2f} s", 60, y + 22, 10, DIM, anchor="right")
        # the same place on the path in every frame
        sx.line(70 + 330 * 60 / 220, y + 4, 70 + 330 * 60 / 220, y + 32, stroke=ORANGE, width=1.2)
    sx.text("b", 430, 26, 14, INK, weight="bold")
    X0, X1, Y0, Y1 = 470, 730, 40, 160
    X = lambda t: X0 + (X1 - X0) * t / T
    Y = lambda v: Y0 + (Y1 - Y0) * (-v) / 24
    sx.line(X0, Y0, X1, Y0, stroke=FAINT, width=0.7)
    sx.line(X0, Y1, X1, Y1, stroke=FAINT, width=0.7)
    sx.polyline([(X(t), Y(v)) for t, v in zip(ts, off)], stroke=BLUE, width=1.6)
    sx.text("offset 0 pt", X0 - 6, Y0 + 4, 9, DIM, anchor="right")
    sx.text("−24 pt", X0 - 6, Y1 + 4, 9, DIM, anchor="right")
    # modulo the period, below
    MY0, MY1 = 220, 280
    MY = lambda v: MY0 + (MY1 - MY0) * ((-v) % P) / P
    pts = []
    for t, v in zip(ts, off):
        pts.append((X(t), MY(v)))
    seg = [pts[0]]
    for a, b in zip(pts, pts[1:]):
        if b[1] < a[1] - 10:
            sx.polyline(seg, stroke=ORANGE, width=1.6)
            seg = []
        seg.append(b)
    sx.polyline(seg, stroke=ORANGE, width=1.6)
    sx.line(X0, MY0, X1, MY0, stroke=FAINT, width=0.7)
    sx.line(X0, MY1, X1, MY1, stroke=FAINT, width=0.7)
    sx.text("mod P: 0", X0 - 6, MY0 + 4, 9, DIM, anchor="right")
    sx.text("12 pt", X0 - 6, MY1 + 4, 9, DIM, anchor="right")
    for t in (0.0, 0.5, 1.0, 1.5, 2.0):
        sx.text(f"{t:.1f} s", X(t), 300, 9, DIM, anchor="center")
    sx.text("two whole periods in the loop: the last frame leads into the first", X0, 330, 9, DIM)
