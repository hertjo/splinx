import numpy as np

from splinx import draw as sx
from splinx.math import number as nb

# The 900 frames of the desk shot on one time axis (seconds above, frames below). Each row is one part of the
# choreography as the scene computes it: the camera's distance from the laptop screen in metres (sampled from the
# Blender camera every 15 frames), then for each move the mean progress over the points it moves, 0 to 1, with the
# scene's own timings (holo_anim.py). The dots are the moments the seven zeros light up as the tracer passes them.
INK, DIM, FAINT = "#16143C", "#6B6F86", "#C9CCDA"
COL = {"cam": "#16143C", "out": "#1EAAF3", "spiral": "#3B5BDB", "line": "#6B67EE", "eq": "#A8608F", "ret": "#E8590C"}
CAM = [0.373, 0.373, 0.375, 0.378, 0.383, 0.394, 0.416, 0.46, 0.53, 0.625, 0.737, 0.861, 0.991, 1.123, 1.251, 1.373,
       1.484, 1.578, 1.647, 1.691, 1.711, 1.72, 1.728, 1.735, 1.743, 1.749, 1.756, 1.762, 1.767, 1.772, 1.777, 1.781,
       1.785, 1.788, 1.792, 1.795, 1.797, 1.799, 1.801, 1.803, 1.805, 1.806, 1.807, 1.808, 1.809, 1.81, 1.81, 1.81,
       1.811, 1.811, 1.811, 1.811, 1.811, 1.811, 1.811, 1.811, 1.81, 1.655, 1.374, 1.16]
CAM_T = [(15 * i) / 30.0 for i in range(len(CAM))] + [899 / 30.0]
CAM = CAM + [1.098]
S3 = lambda x: (lambda c: c * c * (3 - 2 * c))(np.clip(x, 0, 1))
S5 = lambda x: (lambda c: c ** 3 * (c * (6 * c - 15) + 10))(np.clip(x, 0, 1))
rng = np.random.default_rng(0)
u = np.linspace(0, 1, 840)                     # a point's place along t (the relief's columns), or along the curve
ue = np.linspace(0, 1, 400)                    # a glyph point's place along the equation
d_land = (1 - u) * 2.2 + rng.uniform(0, 0.12, u.size)
d_eq = 0.4 + ue * 1.2 + rng.uniform(0, 0.1, ue.size)
zeros = nb.zeta_zeros(12)
zeros = zeros[zeros < 42.0]
ROWS = [
    ("camera", "cam", None),
    ("out of the screen", "out", lambda t: np.r_[S3((t - 5.4 - d_land) / 1.8), S3((t - 5.4 - d_eq) / 1.8)].mean()),
    ("relief to spiral", "spiral", lambda t: S3((t - 13.0 - 2.1 * u) / 2.2).mean()),
    ("zeros light up", "line", None),
    ("spiral to strip", "line", lambda t: S5((t - 20.6 - 1.8 * u) / 2.2).mean()),
    ("equation", "eq", lambda t: S5((t - 22.4 - 0.9 * ue) / 1.6).mean()),
    ("back into the screen", "ret", lambda t: S5((t - 25.8 - 1.0 * u) / 2.0).mean()),
]
X0, W, Y0, RH, GAP = 150, 630, 36, 26, 10
TX = lambda t: X0 + W * t / 30.0
ts = np.linspace(0, 30, 601)
with sx.doc("bg-desk-beats", 800, Y0 + len(ROWS) * (RH + GAP) + 50):
    for t in range(0, 31, 5):
        sx.line(TX(t), Y0 - 8, TX(t), Y0 + len(ROWS) * (RH + GAP) - GAP, stroke=FAINT, width=0.7)
        sx.text(f"{t} s", TX(t), Y0 - 16, 11, DIM, anchor="center")
    for i, (label, key, f) in enumerate(ROWS):
        top = Y0 + i * (RH + GAP)
        base = top + RH
        sx.text(label, X0 - 12, top + RH / 2, 11, INK, anchor="right", valign="middle")
        sx.line(X0, base, X0 + W, base, stroke=FAINT, width=0.8)
        if key == "cam":
            sx.poly([(TX(t), base - RH * (d - 0.3) / 1.6) for t, d in zip(CAM_T, CAM)], stroke=COL[key], width=1.6)
            sx.text("0.37 m", TX(0) + 4, base - RH * 0.07 / 1.6 - 8, 10, DIM)
            sx.text("1.81 m", TX(7.6), base - RH * 1.51 / 1.6, 10, DIM, anchor="right", valign="middle")
        elif f is None:
            for g in zeros:
                sx.circle(TX(19.45 + 1.5 * g / 42.0), top + RH / 2, 2.2, fill=COL[key], stroke=None)
        else:
            sx.poly([(TX(t), base - RH * f(t)) for t in ts], stroke=COL[key], width=1.6)
    yb = Y0 + len(ROWS) * (RH + GAP) - GAP + 6
    sx.line(X0, yb, X0 + W, yb, stroke=INK, width=0.9)
    for fr in (1, 150, 300, 450, 600, 750, 900):
        x = TX((fr - 1) / 30.0)
        sx.line(x, yb, x, yb + 4, stroke=INK, width=0.8)
        sx.text(str(fr), x, yb + 16, 11, DIM, anchor="center")
    sx.text("frame", X0 - 12, yb + 16, 11, DIM, anchor="right")
