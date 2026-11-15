# Examples for splinx.plot.fields. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% iso_bands
import numpy as np
from splinx import draw as sx

f = lambda X, Y: np.exp(-((X - 0.7) ** 2 + Y**2)) + 0.8 * np.exp(-((X + 0.8) ** 2 + (Y - 0.5) ** 2) * 2)

with sx.doc("plot-fields-iso-bands", 240, 240):
    P = sx.Plot(20, 20, 200, 200, (-2, 2), (-2, 2))
    levels = [0.1, 0.3, 0.5, 0.7, 0.9]
    colors = ["#E4E2FF", "#C9C6FF", "#9C9AE8", "#6B67EE", "#29377F"]
    sx.iso_bands(P, f, levels, colors, n=80, stroke="#FFFFFF", width=0.4)   # nested regions {f ≥ level}
    P.frame(grid=False, box=True)

# %% iso_band_paths
import numpy as np
from splinx import draw as sx

xs = ys = np.linspace(-2, 2, 70)
X, Y = np.meshgrid(xs, ys)
F = np.cos(2 * X) * np.cos(2 * Y) * np.exp(-(X**2 + Y**2) / 3)

with sx.doc("plot-fields-iso-band-paths", 240, 240):
    P = sx.Plot(20, 20, 200, 200, (-2, 2), (-2, 2))
    ds = sx.iso_band_paths(F, xs, ys, [0.0, 0.3, 0.6], P)   # one SVG path string per level
    for d, col in zip(ds, ["#C9C6FF", "#6B67EE", "#29377F"]):
        if d:
            sx.session().queue("path.create", d=d, closed=True, appearance={"fill": col, "stroke": None})
    P.frame(grid=False, box=True)

# %% mesh_band_paths
import numpy as np
from splinx import draw as sx

# a triangulated disc (rings of points), and a field over it
cx, cy, R = 120, 120, 95
pts, faces = [(cx, cy)], []
rings, per = 14, 6
for i in range(1, rings + 1):
    n = per * i
    a = np.linspace(0, 2 * np.pi, n, endpoint=False)
    pts += list(zip(cx + R * i / rings * np.cos(a), cy + R * i / rings * np.sin(a)))
xy = np.array(pts)
from scipy.spatial import Delaunay  # noqa: E402
faces = Delaunay(xy).simplices
u, v = (xy[:, 0] - cx) / R, (xy[:, 1] - cy) / R
vals = np.exp(-4 * ((u - 0.3) ** 2 + (v + 0.2) ** 2)) + 0.6 * np.exp(-6 * ((u + 0.4) ** 2 + (v - 0.35) ** 2))

with sx.doc("plot-fields-mesh-band-paths", 240, 240):
    sx.multi([xy[f] for f in faces], closed=True, stroke="#E4E2FF", width=0.3)
    ds = sx.mesh_band_paths(xy, faces, vals, [0.15, 0.35, 0.55, 0.8])
    for d, col in zip(ds, ["#C9C6FF", "#9C9AE8", "#6B67EE", "#29377F"]):
        if d:
            sx.session().queue("path.create", d=d, closed=True, appearance={"fill": col, "stroke": None})
    sx.circle(cx, cy, R, fill=None, stroke="#16143C", width=0.8)

# %% quiver
import numpy as np
from splinx import draw as sx

with sx.doc("plot-fields-quiver", 240, 240):
    P = sx.Plot(20, 20, 200, 200, (-2, 2), (-2, 2))
    g = np.linspace(-1.8, 1.8, 15)
    X, Y = np.meshgrid(g, g)
    U, V = -Y - 0.3 * X, X - 0.3 * Y                    # a spiral sink
    sx.quiver(P, X, Y, U, V, colors=["#9C9AE8", "#6B67EE", "#29377F"], w=0.8)
    P.frame(grid=False, box=True)
