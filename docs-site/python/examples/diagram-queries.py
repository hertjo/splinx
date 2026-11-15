# Examples for splinx.diagram.queries. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% Geom
import numpy as np
from splinx import draw as sx
from splinx.diagram import ad, queries
from splinx.diagram.queries import Geom

# Three shapes as Geoms (a kind and its numbers). From one point: the signed distance to each and the closest
# point on it (dashed), and a ray's first hit on any of them, with the surface normal there.
L = ad.lift
shapes = [Geom("circle", c=L([90.0, 80.0]), r=L(45.0)),
          Geom("box", lo=L([190.0, 40.0]), hi=L([300.0, 110.0])),
          Geom("poly", P=L([[170.0, 190.0], [250.0, 150.0], [300.0, 210.0], [210.0, 235.0]]), closed=True)]
p = np.array([150.0, 150.0])
ray = np.array([-0.35, -1.0])
with sx.doc("diagram-queries-Geom", 340, 260):
    sx.circle(90, 80, 45, fill="#EEF2FF", stroke="#3B5BDB", width=1.4)
    sx.rect(190, 40, 110, 70, fill="#EEF2FF", stroke="#3B5BDB", width=1.4)
    sx.poly(shapes[2].P.value, closed=True, fill="#EEF2FF", stroke="#3B5BDB", width=1.4)
    for g, side in zip(shapes, [-1, 1, 1]):          # each distance on the side of its line away from the ray
        q = queries.closest_point(g, p).value
        d = float(queries.signed_distance(g, p).value)
        sx.line(*p, *q, stroke="#6C6A8E", width=0.9, dash=[4, 3])
        sx.circle(*q, 3, fill="#6C6A8E")
        v = (q - p) / np.linalg.norm(q - p)
        m = (p + q) / 2 + side * 11 * np.array([-v[1], v[0]])
        sx.text(f"{d:.0f}", *m, 10, "#6C6A8E", anchor="center", valign="middle")
    hit, normal = queries.ray_hit(Geom("group", items=shapes), p, ray)
    h, n = hit.value, normal.value
    sx.arrow(p, h, col="#E8590C", w=1.4)
    sx.arrow(h, h + 28 * n, col="#0CA678", w=1.4)
    sx.text("normal", *(h + 28 * n + [-12, -11]), 10, "#0CA678")
    sx.circle(*p, 4.5, fill="#16143C")
