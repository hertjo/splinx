import numpy as np
from splinx import draw as sx

# Inflate, as a height field: every point inside the outline rises by h(s), with s its distance to the outline and R
# the largest such distance, h = d sqrt(1 - (1 - min(s / R, 1))^2). Left, the height over a star (darker is higher). Right, one cut through it along the dashed line:
# the distance s (grey) rises in straight lines with a crease on the ridge; the quarter circle (blue) turns it into a
# rim that stands vertical at the outline and flattens on top. Shown before the mesh's smoothing rounds.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
cx, cy, Ro, Ri = 110, 112, 92, 46
star = np.array([(cx + (Ro if k % 2 == 0 else Ri) * np.sin(np.pi * k / 5), cy - (Ro if k % 2 == 0 else Ri) * np.cos(np.pi * k / 5))
                 for k in range(10)])

def dist(p):
    best = np.full(p.shape[0], np.inf)
    for k in range(10):
        a, b = star[k], star[(k + 1) % 10]
        ab = b - a
        t = np.clip(((p - a) @ ab) / (ab @ ab), 0, 1)
        q = a + t[:, None] * ab
        best = np.minimum(best, np.linalg.norm(p - q, axis=1))
    return best

def inside(p):
    c = np.zeros(p.shape[0], bool)
    for k in range(10):
        a, b = star[k], star[(k + 1) % 10]
        cond = (a[1] > p[:, 1]) != (b[1] > p[:, 1])
        x = a[0] + (p[:, 1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1] + 1e-12)
        c ^= cond & (p[:, 0] < x)
    return c

S = 2  # pt per pixel of the height image
xs, ys = np.arange(cx - Ro, cx + Ro, S) + S / 2, np.arange(cy - Ro, cy + Ro, S) + S / 2
P = np.stack(np.meshgrid(xs, ys), -1).reshape(-1, 2)
ins = inside(P)
s = np.where(ins, dist(P), 0)
R = s.max()
h = np.sqrt(1 - (1 - np.minimum(s / R, 1)) ** 2) * ins
img = np.zeros((len(ys), len(xs), 4), np.uint8)
lo, hi = np.array([238, 241, 251.0]), np.array([59, 91, 219.0])
img[..., :3] = (lo + (hi - lo) * h.reshape(len(ys), len(xs), 1)).astype(np.uint8)
img[..., 3] = np.where(ins.reshape(len(ys), len(xs)), 255, 0)

CUT = cy + 8
line_x = np.linspace(cx - Ro, cx + Ro, 600)
lp = np.stack([line_x, np.full_like(line_x, CUT)], 1)
li = inside(lp)
ls = np.where(li, dist(lp), 0)
lh = np.sqrt(1 - (1 - np.minimum(ls / R, 1)) ** 2) * li
X0, W, BASE, D = 300, 300, 176, 110

with sx.doc("bg-solid-inflate", 640, 236):
    sx.image(img, cx - Ro, cy - Ro, 2 * Ro, 2 * Ro, name="height", smooth=True)
    sx.poly([tuple(p) for p in star], closed=True, stroke=INK, width=1.2)
    sx.line(cx - Ro - 6, CUT, cx + Ro + 6, CUT, stroke=ORANGE, width=1.0, dash=[3, 2])  # lint-ok: the cut runs across the star
    X = lambda x: X0 + (x - (cx - Ro)) / (2 * Ro) * W
    sx.line(X0, BASE, X0 + W, BASE, stroke=INK, width=1.0)
    sx.poly([(X(x), BASE - D * v) for x, v in zip(line_x, ls / R)], stroke="#9AA0B5", width=1.3, dash=[3, 2])
    sx.poly([(X(x), BASE - D * v) for x, v in zip(line_x, lh)], stroke=BLUE, width=1.8)
    k = int(np.argmax(ls))
    sx.tex(r"$h / d$", X(line_x[k]) + 40, BASE - D * lh[k] - 6, 15, BLUE, valign="middle")
    sx.tex(r"$s / R$", X(line_x[k]) - 16, BASE - D * ls[k] / R + 46, 15, DIM, valign="middle")
    sx.text("cut along the dashed line", X0 + W / 2, BASE + 30, 15, DIM, anchor="center")
