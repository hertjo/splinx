import numpy as np
from splinx import draw as sx

# The head from the front, at three times the scale: the whole capture, then cropped to a box round the head so
# the legs and wings in front of it drop away. Capture by Dany Bittel (www.danybittel.ch), CC BY 4.0.
raw = open("cluster-fly.ply", "rb").read()
end = raw.index(b"end_header\n") + len(b"end_header\n")
names = [line.split()[-1] for line in raw[:end].decode().splitlines() if line.startswith("property")]
d = dict(zip(names, np.frombuffer(raw[end:], "<f4").reshape(-1, len(names)).T))
P = np.c_[d["x"], d["y"], d["z"]]
solid = P[1 / (1 + np.exp(-d["opacity"])) > 0.5]           # the opaque splats: surfaces, not haze
T = np.median(solid, 0)                                    # every camera looks at the body's centre
K = 1700.0                                                 # page scale: points per scene unit, the same everywhere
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


HEAD = {"min": [-0.108, -0.118, -0.028], "max": [-0.056, -0.042, 0.055]}     # scene units, read off the side view
T = (np.array(HEAD["min"]) + np.array(HEAD["max"])) / 2                         # look at the middle of the box

with sx.doc("tut-splat-4-crop", 420, 196):
    view(90, 0, 10, 6, 190, 170, crop="robust", min_opacity=8, drop_largest=3)
    view(90, 0, 220, 6, 190, 170, crop=HEAD, min_opacity=8, drop_largest=3)
    sx.tex("front, uncropped", 105, 190, 7, anchor="center", color="#495057")
    sx.tex("cropped to the head", 315, 190, 7, anchor="center", color="#495057")
