import numpy as np
from splinx import draw as sx

# Three standard views of the cluster fly at one scale, with orthographic cameras, and points picked on the
# specimen marked in all three. Capture by Dany Bittel (www.danybittel.ch), CC BY 4.0.
raw = open("cluster-fly.ply", "rb").read()
end = raw.index(b"end_header\n") + len(b"end_header\n")
names = [line.split()[-1] for line in raw[:end].decode().splitlines() if line.startswith("property")]
d = dict(zip(names, np.frombuffer(raw[end:], "<f4").reshape(-1, len(names)).T))
P = np.c_[d["x"], d["y"], d["z"]]
solid = P[1 / (1 + np.exp(-d["opacity"])) > 0.5]           # the opaque splats: surfaces, not haze
T = np.median(solid, 0)                                    # every camera looks at the body's centre
K = 560.0                                                  # page scale: points per scene unit, the same everywhere
FOV = 30.0


def axes(az, el):
    """The camera's right, down and forward directions for an orbit at azimuth az, elevation el (scene up is -y)."""
    up, f0, s0 = np.array([0, -1.0, 0]), np.array([0, 0, 1.0]), np.array([1.0, 0, 0])
    a, e = np.radians(az), np.radians(el)
    z = np.cos(e) * (np.cos(a) * f0 + np.sin(a) * s0) - np.sin(e) * up
    x = np.cross(-up, z)
    x /= np.linalg.norm(x)
    return x, np.cross(z, x), z


def view(az, el, x0, y0, w, h, **clean):
    """Place the capture, orthographic at scale K, and return the map from scene points to the page."""
    dist = h / (2 * K * np.tan(np.radians(FOV / 2)))       # the height that shows h / K scene units
    sx.splat_scene("cluster-fly.ply", x0, y0, w, h, orthographic=True, **clean,
                   camera={"azimuth": az, "elevation": el, "distance": dist, "target": T.tolist(), "fov": FOV,
                           "up": [0, -1, 0]})
    ax, ay, _ = axes(az, el)
    return lambda q: (x0 + w / 2 + K * (np.asarray(q) - T) @ ax, y0 + h / 2 + K * (np.asarray(q) - T) @ ay)


def pick(az, el, u, v, r=4.0):
    """The scene point under (u, v) in a view's own points from its centre: the nearest opaque splat in front."""
    ax, ay, az_ = axes(az, el)
    Q = (solid - T) * K
    near = np.hypot(Q @ ax - u, Q @ ay - v) < r
    return solid[np.flatnonzero(near)[np.argmin(Q[near] @ az_)]]


# points picked once in the side view (in points from its centre at 1000 pt per unit), then found in every view
FEATURES = {"eye": (-108, -17), "calypter": (-25, -25), "wing": (70, -50), "abdomen": (45, 10)}
points = {name: pick(0, 0, u * K / 1000, v * K / 1000) for name, (u, v) in FEATURES.items()}
for name, q in points.items():
    print(f"{name:9s}", np.round(q, 4))

with sx.doc("tut-splat-2-views", 600, 156):
    for (az, el, label), x0 in zip([(0, 0, "side"), (0, 89.9, "top"), (90, 0, "front")], (10, 215, 420)):
        to_page = view(az, el, x0, 6, 180, 140)
        for name, q in points.items():
            px, py = to_page(q)
            sx.dot(float(px), float(py), 2.2, col="#F59F00", stroke="#FFFFFF", width=0.6)
        sx.tex(rf"{label}: azimuth ${az:g}^\circ$, elevation ${round(el)}^\circ$", x0 + 90, 150, 7, anchor="center",
               color="#495057")
