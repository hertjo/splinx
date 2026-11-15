# Examples for splinx.anim.lift. Each cell starts with "# %% <name>" and runs on its own; the video it writes is shown.

# %% lift
import numpy as np
from splinx import draw as sx

P = sx.Plot(50, 20, 200, 130, (-2, 2), (-2, 2))
f = lambda x, y: np.exp(-(x ** 2 + y ** 2))


def contours():                                             # a flat drawing: the grid of the graph of f
    s = np.linspace(-2, 2, 40)
    for v in np.linspace(-2, 2, 11):
        P.line(s, 0 * s + v, "#3B5BDB", 0.9)
        P.line(0 * s + v, s, "#3B5BDB", 0.9)


def heights(x, y):                                          # page points to pt above the plane
    u, v = (x - 150) / 50, -(y - 85) / 32.5
    return 60 * f(u, v)


def scene(t):
    sx.lift(contours, min(1.0, 1.4 * t), heights=heights, zoom=0.9)


sx.Anim("lift", 300, 170, scene=scene, duration=2.5, fps=12).mp4()

# %% dissolve
import numpy as np
from splinx import draw as sx

h, w = 90, 140
y, x = np.mgrid[0:h, 0:w]
a = np.dstack([40 + 0 * x, 90 + x, 220 + 0 * x]).clip(0, 255).astype(np.uint8)            # a blue ramp
b = np.dstack([230 + 0 * x, 130 + (y * 1.2), 40 + 0 * x]).clip(0, 255).astype(np.uint8)   # an orange ramp


def scene(t):
    u = min(1.0, max(0.0, 1.5 * t - 0.25))
    sx.dissolve(a, b, u, 10, 35, 135, 90, style="noise", seed=2)
    sx.dissolve(a, b, u, 155, 35, 135, 90, style="wipe", angle=30)
    sx.text("noise", 77, 145, 10, "#6C6A8E", anchor="center")
    sx.text("wipe", 222, 145, 10, "#6C6A8E", anchor="center")


sx.Anim("dissolve", 300, 160, scene=scene, duration=2.5, fps=12).mp4()
