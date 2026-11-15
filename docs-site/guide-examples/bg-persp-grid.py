import numpy as np
from splinx import draw as sx

# A two-point grid built as the app builds it: each plane is the homography H = [c_u  c_v  O], with O the origin
# where the planes meet and, for each receding axis, c = (VP, 1) / l, l the viewer's distance to that vanishing point.
# Equal cells along a receding axis land at O + (VP - O) u / (u + l): they shrink towards the vanishing point and
# never reach it. Station point at 45 degrees, as the default.
INK, DIM, BLUE, ORANGE, GREEN = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C", "#2EB84A"
W, Hh = 640, 300
horizon, ground, ox = 0.30 * Hh, 0.86 * Hh, 0.46 * W
vl0, vr0 = 0.04 * W, 0.98 * W
# the station point and its distances (PerspectiveGrid::station and ::foreshortening, angle 45 degrees)
ang = np.radians(45)
w = vr0 - vl0
sx_, sd = vl0 + w * np.cos(ang) ** 2, w * np.sin(ang) * np.cos(ang)
ll = 1 / np.hypot(sd, vl0 - sx_)
lr = 1 / np.hypot(sd, vr0 - sx_)
cX = np.array([vr0 * lr, horizon * lr, lr])   # right axis
cZ = np.array([vl0 * ll, horizon * ll, ll])   # left axis
cY = np.array([0.0, -1.0, 0.0])               # up
O = np.array([ox, ground, 1.0])

def P(H, u, v):
    q = H @ np.array([u, v, 1.0])
    return q[0] / q[2], q[1] / q[2]

planes = [(np.column_stack([cX, cZ, O]), GREEN, 300, 300, 45), (np.column_stack([cZ, cY, O]), BLUE, 300, 150, 90),
          (np.column_stack([cX, cY, O]), ORANGE, 300, 150, 90)]
cell = 30

with sx.doc("bg-persp-grid", W, Hh):
    sx.line(10, horizon, W - 10, horizon, stroke=DIM, width=0.8)
    sx.text("horizon", 0.22 * W, horizon - 8, 15, DIM, anchor="center")
    for H, col, eu, ev, op in planes:
        for u in np.arange(0, eu + 1e-9, cell):
            sx.line(*P(H, u, 0), *P(H, u, ev), stroke=col, width=0.8, opacity=op)  # lint-ok: grid lines meet at the planes' edges
        for v in np.arange(0, ev + 1e-9, cell):
            sx.line(*P(H, 0, v), *P(H, eu, v), stroke=col, width=0.8, opacity=op)  # lint-ok: grid lines meet at the planes' edges
    for x, name in ((vl0, r"$\mathrm{VP}_L$"), (vr0, r"$\mathrm{VP}_R$")):
        sx.circle(x, horizon, 3.2, fill=INK, stroke=None)
        sx.tex(name, x, horizon - 12, 15, INK, anchor="center")
    sx.circle(ox, ground, 3.2, fill=INK, stroke=None)
    sx.tex(r"$O$", ox + 8, ground + 16, 15, INK)
