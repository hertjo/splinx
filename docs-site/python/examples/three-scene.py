# Examples for splinx.three.scene. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% Scene3D
import numpy as np
from splinx import draw as sx

x = np.linspace(-2, 2, 60)
X, Y = np.meshgrid(x, x)
Z = np.sin(1.6 * X) * np.cos(1.6 * Y) * np.exp(-(X**2 + Y**2) / 5)

with sx.doc("three-scene-scene3d", 320, 230):
    S = sx.Scene3D(320, 230, az=-60, el=28, box=((-2, 2), (-2, 2), (-1, 1)), aspect=(1, 1, 0.45))
    S.floor()
    S.surface(X, Y, Z, zlim=(-1, 1))                    # shaded, z-buffered
    S.place()
    S.mesh(X, Y, Z, every=(5, 5), col="#FFFFFF", w=0.3)   # vector grid lines, cut where hidden
    S.axes_labels("$x$", "$y$", "$z$")

# %% Camera
from splinx import draw as sx

def scene(cam, ox, name):
    S = sx.Scene3D(150, 140, camera=cam, box=((-1, 1), (-1, 1), (0, 1.2)), aspect=(1, 1, 0.6), ox=ox, fit="sphere")
    S.floor()
    S.cuboid((-0.4, -0.4, 0.3), 0.6, color="#3B5BDB")
    S.cone((0.5, 0.4, 0.0), 0.35, 0.9, color="#E8862A")
    S.place(name)

with sx.doc("three-scene-camera", 460, 165):
    for k, cam in enumerate([sx.Camera(-60, 25, 1.2), sx.Camera(20, 10, 1.2), sx.Camera(-60, 80, 1.3)]):
        scene(cam, 5 + 152 * k, f"view{k}")
        sx.text(f"az {cam.az:g}°, el {cam.el:g}°", 80 + 152 * k, 158, 8, "#6C6A8E", anchor="center")

# %% orbit
from splinx import draw as sx

with sx.doc("three-scene-orbit", 460, 130):
    for k, t in enumerate([0, 0.125, 0.25, 0.375]):
        cam = sx.orbit(t, az0=-60, el=25, zoom=1.5)               # a quarter of the way round is +90° of azimuth
        S = sx.Scene3D(110, 110, camera=cam, box=((-1, 1), (-1, 1), (0, 1)), aspect=(1, 1, 0.5), ox=5 + 115 * k,
                       fit="sphere")
        S.floor()
        S.torus((0, 0, 0.25), 0.6, 0.22, color="#6B67EE")
        S.cuboid((0.6, 0.6, 0.15), 0.3, color="#E8862A")
        S.place(f"orbit{k}")
        sx.text(f"t = {t:g}", 60 + 115 * k, 122, 8, "#6C6A8E", anchor="center")

# %% camera_path
import numpy as np
from splinx import draw as sx

keys = [(0, sx.Camera(-60, 20, 1.0)), (0.5, sx.Camera(0, 50, 1.3)), (1, sx.Camera(60, 15, 1.0))]
ts = np.linspace(0, 1, 60)
cams = [sx.camera_path(keys, t) for t in ts]           # smooth through the keys, easing in and out

with sx.doc("three-scene-camera-path", 340, 200):
    P = sx.Plot(40, 20, 280, 150, (0, 1), (-70, 70))
    P.frame(xt="auto", yt="auto", xl="$t$", yl="degrees", grid=True)
    P.line(ts, [c.az for c in cams], "#3B5BDB", 1.6)
    P.line(ts, [c.el for c in cams], "#E8862A", 1.6)
    for t, c in keys:
        P.dots([t], [c.az], r=3, col="#3B5BDB")
        P.dots([t], [c.el], r=3, col="#E8862A")
    sx.legend([("azimuth", "#3B5BDB", "line"), ("elevation", "#E8862A", "line")], 200, 10, row=True)
