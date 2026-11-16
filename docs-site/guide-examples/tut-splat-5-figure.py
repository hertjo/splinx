import numpy as np
from splinx import draw as sx

# A specimen plate of the cluster fly: side and top views at one scale, the head cropped from the front, with
# callouts and scale bars. Capture by Dany Bittel (www.danybittel.ch), CC BY 4.0.
raw = open("cluster-fly.ply", "rb").read()
end = raw.index(b"end_header\n") + len(b"end_header\n")
names = [line.split()[-1] for line in raw[:end].decode().splitlines() if line.startswith("property")]
d = dict(zip(names, np.frombuffer(raw[end:], "<f4").reshape(-1, len(names)).T))
P = np.c_[d["x"], d["y"], d["z"]]
solid = P[1 / (1 + np.exp(-d["opacity"])) > 0.5]           # the opaque splats: surfaces, not haze
T = np.median(solid, 0)                                    # the body's centre
FOV = 30.0


HEAD = {"min": [-0.108, -0.118, -0.028], "max": [-0.056, -0.042, 0.055]}     # the crop of step 4
HEAD_T = (np.array(HEAD["min"]) + np.array(HEAD["max"])) / 2
INK, GREY, MARK = "#212529", "#495057", "#F59F00"


def axes(az, el):
    """The camera's right, down and forward directions for an orbit at azimuth az, elevation el (scene up is -y)."""
    up, f0, s0 = np.array([0, -1.0, 0]), np.array([0, 0, 1.0]), np.array([1.0, 0, 0])
    a, e = np.radians(az), np.radians(el)
    z = np.cos(e) * (np.cos(a) * f0 + np.sin(a) * s0) - np.sin(e) * up
    x = np.cross(-up, z)
    x /= np.linalg.norm(x)
    return x, np.cross(z, x), z


def view(az, el, x0, y0, w, h, k, target=T, **clean):
    """Place the capture, orthographic at k points per scene unit, and return the map from scene points to the page."""
    sx.splat_scene("cluster-fly.ply", x0, y0, w, h, orthographic=True, min_opacity=8, drop_largest=3, **clean,
                   camera={"azimuth": az, "elevation": el, "distance": h / (2 * k * np.tan(np.radians(FOV / 2))),
                           "target": [float(v) for v in target], "fov": FOV, "up": [0, -1, 0]})
    ax, ay, _ = axes(az, el)
    return lambda q: tuple(float(v) for v in (x0 + w / 2 + k * (np.asarray(q) - target) @ ax,
                                              y0 + h / 2 + k * (np.asarray(q) - target) @ ay))


def pick(az, el, u, v, k, target=T, r=4.0):
    """The scene point under (u, v), in points from a view's centre at scale k: the nearest opaque splat in front."""
    ax, ay, az_ = axes(az, el)
    Q = (solid - target) * k
    near = np.hypot(Q @ ax - u, Q @ ay - v) < r
    return solid[np.flatnonzero(near)[np.argmin(Q[near] @ az_)]]


# calibration: the capture has no units, so one known length sets them (body length, front of the head to the
# tip of the abdomen, both picked in the side view)
BODY_MM = 8.0
body = np.linalg.norm(pick(0, 0, -123, 0, 1000) - pick(0, 0, 78, 40, 1000, r=6))
MM = BODY_MM / body                                        # millimetres per scene unit
print(f"body {body:.4f} scene units, so 1 unit = {MM:.1f} mm")


def scale_bar(x, y, mm, k):
    n = mm / MM * k
    sx.line(x, y, x + n, y, color=INK, width=1.4, cap="butt")
    sx.tex(f"${mm:g}$ mm", x + n / 2, y + 9, 6.5, anchor="center")


def callout(to_page, q, text, lx, ly, side="left"):
    """A label at (lx, ly), its leader to the point q of the specimen, which is marked by a small ring."""
    px, py = to_page(q)
    end = lx - 3 if side == "left" else lx + 3
    sx.line(px, py, end, ly - 2.3, color=INK, width=0.5)
    sx.dot(px, py, 1.6, col=MARK, stroke="#FFFFFF", width=0.5)
    sx.tex(text, lx, ly, 6.5, color=INK, anchor=side)


with sx.doc("tut-splat-5-figure", 560, 452):
    # a: the side view, 1000 pt per unit
    side = view(0, 0, 80, 22, 300, 190, 1000)
    sx.tex(r"\textbf{a}", 12, 18, 9)
    for name, (u, v), (lx, ly, al) in [("compound eye", (-108, -17), (62, 62, "right")),
                                       ("thorax", (-45, -10), (130, 30, "left")),
                                       ("calypter", (-25, -25), (405, 66, "left")),
                                       ("wing", (70, -50), (405, 40, "left")),
                                       ("abdomen", (45, 10), (405, 128, "left")),
                                       ("hind leg", (110, 75), (405, 182, "left"))]:
        callout(side, pick(0, 0, u, v, 1000), name, lx, ly, al)
    scale_bar(80, 222, 2, 1000)

    # b: the top view; c: the head from the front, cropped to it, at twice the scale of a
    view(0, 89.9, 30, 250, 250, 165, 760)
    sx.tex(r"\textbf{b}", 12, 252, 9)
    scale_bar(40, 424, 2, 760)
    front = view(90, 0, 380, 250, 170, 165, 2000, target=HEAD_T, crop=HEAD)
    sx.tex(r"\textbf{c}", 300, 252, 9)
    for name, (u, v), ly in [("compound eye", (-68, -6), 310), ("antenna", (-15, 4), 352),
                             ("mouthparts", (4, 52), 392)]:
        callout(front, pick(90, 0, u, v, 2000, target=HEAD_T), name, 360, ly, "right")
    scale_bar(490, 424, 0.5, 2000)
    sx.tex(r"Capture: Dany Bittel (danybittel.ch), CC BY 4.0. Scale from an assumed body length of 8 mm.", 12, 446,
           6, color=GREY)
