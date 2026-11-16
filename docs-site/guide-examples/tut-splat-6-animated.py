import numpy as np
from splinx import draw as sx

# The specimen plate as a 12-second loop: the camera turns once round the cluster fly, slows and comes in close as it
# passes the head, and the callouts follow their points on the body, fading while a point is turned away.
# Capture by Dany Bittel (www.danybittel.ch), CC BY 4.0.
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


# every frame's layout, worked out in advance: where each anchor lands, whether the body hides it, which way its label
# points and how far out the silhouette reaches that way
cams = [camera(f / N) for f in range(N)]
anchor = np.zeros((N, len(A), 2))
seen = np.zeros((N, len(A)))
out = np.zeros((N, len(A), 2))
for f, cam in enumerate(cams):
    page, depth = project(solid, cam)
    anchor[f], da = project(A, cam)
    for i, (name, q) in enumerate(POINTS):
        near = np.hypot(*(page - anchor[f, i]).T) < 5
        inside = 20 < anchor[f, i, 0] < W - 20 and 70 < anchor[f, i, 1] < H - 50
        seen[f, i] = inside and da[i] <= depth[near].min() + 0.004   # nothing opaque in front of it
        out[f, i] = project(q + LIFT.get(name, 0), cam)[0][0] - project(T, cam)[0][0]
fade = np.clip((smooth(seen, 0.2) - 0.25) / 0.5, 0, 1)
fade = fade * fade * (3 - 2 * fade)
out = smooth(out, 0.35)
out /= np.linalg.norm(out, axis=2, keepdims=True)
size = {name: sx.texbox(name, 13) for name, _ in POINTS}
half = np.array([[size[n]["w"] / 2 + 4, size[n]["h"] / 2 + 3] for n, _ in POINTS])


def clear_of(rel, u, h, s):
    """The least distance >= s along u at which a box of half sizes h, centred there, holds none of the points rel."""
    with np.errstate(divide="ignore", invalid="ignore"):
        lo = np.where(np.abs(u) > 1e-9, np.minimum((rel - h) / u, (rel + h) / u), -np.inf)
        hi = np.where(np.abs(u) > 1e-9, np.maximum((rel - h) / u, (rel + h) / u), np.inf)
    inside_now = np.abs(u) <= 1e-9
    lo = np.where(inside_now & (np.abs(rel) > h), np.inf, lo)      # never inside along that axis
    a, b = lo.max(1), hi.min(1)                                    # the stretch of s where the box holds a point
    keep = (a < b) & (b > s)
    for a_, b_ in sorted(zip(a[keep], b[keep])):
        if a_ > s:
            break
        s = max(s, b_)
    return s


# how far out each label must go along its direction so that it covers none of the body
reach = np.zeros((N, len(A)))
for f, cam in enumerate(cams):
    page = project(body, cam)[0]
    for i in range(len(A)):
        reach[f, i] = clear_of(page - anchor[f, i], out[f, i], half[i], 22 + (half[i] * np.abs(out[f, i])).sum())
reach = smooth(np.minimum(reach, 260), 0.25)


def keep_in(c):
    return np.clip(c, [14, 72] + half, [W - 14, H - 50] - half)


label = np.zeros((N, len(A), 2))
for f, cam in enumerate(cams):
    page, u = project(body, cam)[0], out[f]
    c = keep_in(anchor[f] + u * reach[f][:, None])
    for _ in range(3):
        for _ in range(15):                                # labels that overlap move apart, up and down
            for i in range(len(A)):
                for j in range(i + 1, len(A)):
                    gap = half[i] + half[j] - np.abs(c[i] - c[j])
                    if min(fade[f, i], fade[f, j]) > 0.02 and (gap > -6).all():
                        s = 1.0 if c[i, 1] >= c[j, 1] else -1.0
                        c[i, 1] += s * (gap[1] + 6) / 2
                        c[j, 1] -= s * (gap[1] + 6) / 2
            c = keep_in(c)
        for i in range(len(A)):                            # and any that came onto the body move out again
            c[i] += u[i] * clear_of(page - c[i], u[i], half[i], 0)
        c = keep_in(c)
    label[f] = c
label = smooth(label, 0.12)

# a label also fades while it would cover the body, overlap or repeat a label before it, stand far from its point or
# swing across to the other side
clear = np.ones((N, len(A)))
step = np.linalg.norm(label - np.roll(label, 1, axis=0), axis=2)
for f, cam in enumerate(cams):
    page = project(body, cam)[0]
    for i in range(len(A)):
        covered = (np.abs(page - label[f, i]) < half[i] - 2).all(1).sum() > 3
        hidden = any(fade[f, j] > 0.3 and (POINTS[j][0] == POINTS[i][0]          # one label per name
                                           or (np.abs(label[f, i] - label[f, j]) < half[i] + half[j]).all())
                     for j in range(i))
        far = np.linalg.norm(label[f, i] - anchor[f, i]) > 140
        clear[f, i] = not (covered or hidden or far or step[f, i] > 4 or step[(f + 1) % N, i] > 4)
clear = np.min([np.roll(clear, k, axis=0) for k in range(-6, 7)], axis=0)    # a little before and after, too
clear = np.clip((smooth(clear, 0.15) - 0.3) / 0.4, 0, 1)
fade *= clear * clear * (3 - 2 * clear)


def scene(t):
    f = int(round(t * N)) % N
    az, el, k, target = cams[f]
    sx.splat_scene("cluster-fly.ply", 0, CY - H / 2, W, H, orthographic=True, crop="none", min_opacity=8, drop_largest=3,
                   camera={"azimuth": float(az), "elevation": float(el), "fov": FOV, "up": [0, -1, 0],
                           "distance": float(H / (2 * k * np.tan(np.radians(FOV / 2)))),
                           "target": [float(v) for v in target]})
    for i, (name, _) in enumerate(POINTS):
        o = 100 * fade[f, i]
        if o < 2:
            continue
        (px, py), (cx, cy) = anchor[f, i], label[f, i]
        ex, ey = np.clip([px, py], label[f, i] - half[i], label[f, i] + half[i])    # the label's nearest edge
        sx.line(float(px), float(py), float(ex), float(ey), color=INK, width=0.6, opacity=o)
        sx.dot(float(px), float(py), 2.2, col=MARK, stroke="#FFFFFF", width=0.7, opacity=o)
        sx.tex(name, float(cx), float(cy), 13, color=INK, anchor="center", valign="middle", opacity=o)
    sx.tex(r"Cluster fly, \textit{Pollenia}", 28, 40, 17, color=INK)
    sx.tex("Gaussian splat capture, orthographic views", 28, 58, 10, color=GREY)
    n = 2 / MM * k                                         # 2 mm at this frame's scale
    sx.line(W - 28 - n, H - 34, W - 28, H - 34, color=INK, width=1.6, cap="butt")
    sx.tex("2 mm", W - 28 - n / 2, H - 18, 10, color=INK, anchor="center")
    sx.tex("Capture: Dany Bittel (danybittel.ch), CC BY 4.0. Scale from an assumed body length of 8 mm.", 28, H - 18,
           9, color=GREY)


sx.Anim("tut-splat-6-animated", W, H, scene=scene, duration=SECONDS, fps=FPS).mp4()
