# Examples for splinx.three.arrows. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% arrows
import numpy as np
from splinx import draw as sx
from splinx.three.arrows import arrows

with sx.doc("three-arrows-arrows", 300, 240):
    S = sx.Scene3D(300, 240, az=-55, el=22, box=((-1.5, 1.5), (-1.5, 1.5), (-1.5, 1.5)), aspect=(1, 1, 1))
    S.floor()
    S.sphere((0, 0, 0), 0.6, color="#C9C6FF", n=28)
    a = np.linspace(0, 2 * np.pi, 8, endpoint=False)
    starts = np.c_[0.6 * np.cos(a), 0.6 * np.sin(a), np.zeros(8)]
    arrows(S, starts, vectors=starts * 1.3, color="#3B5BDB", width=1.6, tip=7)   # outward normals
    arrows(S, [(0, 0, 0.6)], ends=[(0, 0, 1.5)], color="#E8862A", width=2, tip=8)
    S.place()

# %% field
import numpy as np
from splinx import draw as sx
from splinx.three.arrows import field

with sx.doc("three-arrows-field", 300, 240):
    S = sx.Scene3D(300, 240, az=-60, el=24, box=((-2, 2), (-2, 2), (-2, 2)), aspect=(1, 1, 1))
    S.floor()
    s = field(S, lambda X, Y, Z: (-Y, X, 0.4 * Z), n=4, stops=[(0, "#9C9AE8"), (1, "#3B5BDB")])   # a swirl
    S.place()
    sx.text(f"scale {s:.2f}", 10, 232, 8, "#6C6A8E")
