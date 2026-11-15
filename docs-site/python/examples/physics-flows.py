# Examples for splinx.physics.flows. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% streamlines
import numpy as np
from splinx import draw as sx
from splinx.physics.flows import streamlines

f = lambda x, y: (y, -np.sin(x) - 0.25 * y)          # a damped pendulum's phase plane

with sx.doc("physics-flows-streamlines", 340, 210):
    P = sx.Plot(30, 10, 300, 180, (-3, 3), (-1.8, 1.8))
    P.frame(xt="auto", yt="auto", xl=r"$\theta$", yl=r"$\dot\theta$", grid=False)
    lines = streamlines(P, f, density=1.2)            # evenly spaced polylines, in pt
    sx.multi(lines, stroke="#3B5BDB", width=0.8)

# %% vector_field
import numpy as np
from splinx import draw as sx

with sx.doc("physics-flows-vector-field", 240, 240):
    P = sx.Plot(20, 20, 200, 200, (-2, 2), (-2, 2))
    P.frame(grid=False, box=True)
    sx.vector_field(P, lambda x, y: (x - y - x * (x**2 + y**2) / 3, x + y - y * (x**2 + y**2) / 3), n=14)
    t = np.linspace(0, 2 * np.pi, 200)
    P.line(np.sqrt(3) * np.cos(t), np.sqrt(3) * np.sin(t), "#E8862A", 1.4)   # the limit cycle r = √3

# %% Flow
import numpy as np
from splinx import draw as sx

P = sx.Plot(10, 10, 300, 170, (-3, 3), (-1.7, 1.7))
f = lambda x, y: (y, -np.sin(x) - 0.25 * y)

sx.add(lambda: P.frame(grid=False, box=True))
sx.add(lambda: P.streamlines(f, density=1.1, col="#C9CCDA", w=0.6))
sx.play(sx.Flow(P, f, density=1.1, color="#3B5BDB", cycles=1.5, length=0.35), duration=2.5, ease="linear")
sx.Anim("physics-flows-flow", 320, 190, fps=24).mp4()
