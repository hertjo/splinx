# Examples for splinx.three.axes3d. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% ThreeDAxes
import numpy as np
from splinx import draw as sx

T = np.linspace(-2, 2, 300)
with sx.doc("three-axes3d-threedaxes", 320, 260):
    S = sx.ThreeDAxes(320, 260, x_range=(-3, 3, 1), y_range=(-3, 3, 1), z_range=(-2, 2, 1),
                      camera=sx.Camera(-55, 22, 1.25), margin=6)
    S.sphere((0, 0, 0), 1.0, color="#3B5BDB", n=28)
    S.place()
    S.axes(planes="xy", size=7)                         # ticks, numbers, names and the xy grid
    S.lines([(1.6 * np.cos(4 * T + 0.5), 1.6 * np.sin(4 * T + 0.5), T)], "#E8862A", 1.2)   # a helix, cut where hidden
