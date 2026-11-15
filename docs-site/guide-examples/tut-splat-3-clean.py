import numpy as np
from splinx import draw as sx

# Cleaning up the capture: what the faint-splat and big-blob filters remove, at a setting that keeps the wings
# and at one that goes too far. Capture by Dany Bittel (www.danybittel.ch), CC BY 4.0.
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


settings = [("as captured", {}),
            (r"min\_opacity $8$, drop\_largest $3$", {"min_opacity": 8, "drop_largest": 3}),
            (r"min\_opacity $40$: the wings thin out", {"min_opacity": 40})]

with sx.doc("tut-splat-3-clean", 600, 156):
    for (label, clean), x0 in zip(settings, (10, 215, 420)):
        view(0, 0, x0, 6, 180, 140, crop="robust", **clean)
        sx.tex(label, x0 + 90, 150, 7, anchor="center", color="#495057")
