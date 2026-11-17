import numpy as np
from splinx import draw as sx

# The tutorial's turning loop, recomputed with its own camera and anchors (capture by Dany Bittel, www.danybittel.ch,
# CC BY 4.0). (a) The scale K of every frame, as the length of the 2 mm bar, and the camera distance d that the
# script derives from it. (b) Whether the compound eye's anchor is visible, on the near and the far side of the body:
# the yes-or-no test of each frame (grey) and the same smoothed over 0.2 s, wrapping round the loop (blue).
raw = open("cluster-fly.ply", "rb").read()
end = raw.index(b"end_header\n") + len(b"end_header\n")
names = [line.split()[-1] for line in raw[:end].decode().splitlines() if line.startswith("property")]
d = dict(zip(names, np.frombuffer(raw[end:], "<f4").reshape(-1, len(names)).T))
P = np.c_[d["x"], d["y"], d["z"]]
alpha = 1 / (1 + np.exp(-d["opacity"]))
solid = P[alpha > 0.5]                                     # the opaque splats: surfaces, not haze
body = P[alpha > 0.1]                                      # with the hairs and the wing membranes: the silhouette
T = np.median(solid, 0)
HEAD = {"min": [-0.108, -0.118, -0.028], "max": [-0.056, -0.042, 0.055]}     # the crop box of step 4
HEAD_T = (np.array(HEAD["min"]) + np.array(HEAD["max"])) / 2
W, H, FPS, SECONDS, FOV = 800, 500, 30, 12, 30.0
CY = H / 2 + 22                                            # the view's centre on the page, below the title
N = FPS * SECONDS
INK, GREY, MARK = "#212529", "#6C757D", "#F59F00"


def axes(az, el):
    """The camera's right, down and forward directions for an orbit at azimuth az, elevation el (scene up is -y)."""
    up, f0, s0 = np.array([0, -1.0, 0]), np.array([0, 0, 1.0]), np.array([1.0, 0, 0])
    a, e = np.radians(az), np.radians(el)
    z = np.cos(e) * (np.cos(a) * f0 + np.sin(a) * s0) - np.sin(e) * up
    x = np.cross(-up, z)
    x /= np.linalg.norm(x)
    return x, np.cross(z, x), z


def pick(az, el, u, v, k, target=T, r=4.0):
    """The scene point under (u, v), in points from a view's centre at scale k: the nearest opaque splat in front."""
    ax, ay, az_ = axes(az, el)
    Q = (solid - target) * k
    near = np.hypot(Q @ ax - u, Q @ ay - v) < r
    return solid[np.flatnonzero(near)[np.argmin(Q[near] @ az_)]]


MM = 8.0 / np.linalg.norm(pick(0, 0, -123, 0, 1000) - pick(0, 0, 78, 40, 1000, r=6))   # mm per unit, as in step 5
# the anchors, picked in the side view (the antenna in the cropped front view) as in step 5, and the same points on
# the far side: the opaque splats nearest to their mirror images in the body's plane of symmetry
SIDE = [("compound eye", pick(0, 0, -108, -17, 1000)), ("thorax", pick(0, 0, -45, -10, 1000)),
        ("wing", pick(0, 0, 70, -50, 1000)), ("abdomen", pick(0, 0, 45, 10, 1000)),
        ("hind leg", pick(0, 0, 110, 75, 1000))]
mirror = lambda q: solid[np.argmin(np.linalg.norm(solid - q * [1, 1, -1] - [0, 0, 2 * T[2]], axis=1))]
POINTS = SIDE + [("antenna", pick(90, 0, -15, 4, 2000, target=HEAD_T))] + [(n, mirror(q)) for n, q in SIDE]
LIFT = {"thorax": np.array([0, -0.06, 0])}                 # its label goes up: the thorax is the turn's middle
A = np.array([q for _, q in POINTS])


def camera(t):
    """Azimuth, elevation, scale (pt per unit) and target at t in [0, 1): one turn, slower and closer at the head."""
    s = 2 * np.pi * (t - 0.3)                              # the head is passed at t = 0.3
    near = ((1 + np.cos(s)) / 2) ** 4                      # 0 for most of the turn, 1 at the head
    az = 60 + 360 * (t - 0.3) - 0.45 * 360 * np.sin(s) / (2 * np.pi)
    return az, 16 - 8 * np.cos(s), 1250 * (1 + 0.5 * near), T + 0.45 * near * (HEAD_T - T)


def project(Q, cam):
    """Scene points to the page, and their depth along the view."""
    az, el, k, target = cam
    ax, ay, az_ = axes(az, el)
    D = np.atleast_2d(Q) - target
    return np.c_[W / 2 + k * D @ ax, CY + k * D @ ay], D @ az_


def smooth(a, seconds):
    """A Gaussian blur over the frames that wraps round, so the loop stays seamless."""
    i = np.arange(N)
    g = np.exp(-0.5 * (np.minimum(i, N - i) / (seconds * FPS)) ** 2)
    a = np.asarray(a, float)
    G = np.fft.fft(g / g.sum()).reshape((N,) + (1,) * (a.ndim - 1))
    return np.real(np.fft.ifft(np.fft.fft(a, axis=0) * G, axis=0))


cams = [camera(f / N) for f in range(N)]
WHICH = [0, 6]                                             # the compound eye, near side and far side
seen = np.zeros((N, len(WHICH)))
for f, cam in enumerate(cams):
    page, depth = project(solid, cam)
    anc, da = project(A[WHICH], cam)
    for j, i in enumerate(WHICH):
        near = np.hypot(*(page - anc[j]).T) < 5
        inside = 20 < anc[j, 0] < W - 20 and 70 < anc[j, 1] < H - 50
        seen[f, j] = inside and da[j] <= depth[near].min() + 0.004
soft = smooth(seen, 0.2)
ts = np.arange(N) / FPS
K = np.array([c[2] for c in cams])
bar = 2 / MM * K
dist = H / (2 * K * np.tan(np.radians(FOV / 2)))
BLUE, DIM, FAINT, ORANGE = "#3B5BDB", "#6B6F86", "#C9CCDA", "#E8590C"
INK = "#16143C"

with sx.doc("bg-splat-visibility", 660, 310):
    X0, WW = 90, 540
    Pa = sx.Plot(X0, 30, WW, 70, (0, SECONDS), (bar.min() * 0.9, bar.max() * 1.08))
    Pa.frame(xt=[(v, "") for v in range(0, 13, 2)], yt=[(v, f"${v:.0f}$") for v in (bar.min(), bar.max())],
             grid=False, size=12)
    Pa.line(ts, bar, col=ORANGE, w=1.6)
    sx.text("2 mm bar (pt)", Pa.x0 + 6, Pa.y0 - 10, 12, ORANGE)
    fh = ts[np.argmax(bar)]
    sx.tex(rf"$d = {dist.min():.2f}$ at the head", Pa.X(fh) + 70, Pa.Y(bar.max()) + 4, 12, DIM)
    sx.tex(rf"$d = {dist.max():.2f}$", Pa.X(10), Pa.Y(bar.min()) - 8, 12, DIM, anchor="center")
    y = 138
    sx.rect(X0, y - 5, 14, 9, fill="#E9EBF2", stroke=FAINT, width=0.6)
    sx.text("visible in the frame", X0 + 20, y, 12, DIM, valign="middle")
    sx.line(X0 + 160, y, X0 + 180, y, stroke=BLUE, width=1.6)
    sx.text("smoothed over 0.2 s", X0 + 186, y, 12, BLUE, valign="middle")
    for j, (name, y0) in enumerate((("near eye", 158), ("far eye", 220))):
        Q = sx.Plot(X0, y0, WW, 46, (0, SECONDS), (0, 1))
        sx.line(Q.x0, Q.Y(0), Q.x0 + Q.w, Q.Y(0), stroke=INK, width=0.6)
        Q.steps(np.r_[ts, SECONDS], seen[:, j], col=FAINT, w=0.6, fill="#E9EBF2")
        Q.line(ts, soft[:, j], col=BLUE, w=1.6)
        sx.text(name, Q.x0 - 10, Q.Y(0.5), 12, INK, anchor="right", valign="middle")
    for v in range(0, 13, 2):
        sx.line(Q.X(v), Q.Y(0), Q.X(v), Q.Y(0) + 4, stroke=INK, width=0.6)
        sx.tex(f"${v}$", Q.X(v), Q.Y(0) + 18, 12, DIM, anchor="center")
    sx.text("seconds", Q.x0 + Q.w / 2, Q.Y(0) + 36, 12, DIM, anchor="center")
