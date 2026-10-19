"""Stream lines of a damped oscillator's phase plane, and a flow running along them.

Run from the app's Script panel to watch it on the timeline, or: python examples/physics/phase_flow.py (writes figs/*.mp4).
"""
import numpy as np
from splinx import draw as sx

P = sx.Plot(20, 10, 340, 190, (-3, 3), (-1.7, 1.7))
f = lambda x, y: (y, -np.sin(x) - 0.25 * y)

sx.add(lambda: P.frame(grid=False))
sx.play(sx.Create(lambda: P.streamlines(f, density=1.3, col="#C9CCDA", w=0.7)), duration=1.5)
sx.play(sx.Flow(P, f, density=1.3, color="#3B5BDB", cycles=3, length=0.35), duration=6, ease="linear")
sx.Anim("flow", 380, 215, fps=30).mp4()   # from the app's Script panel: also its timeline
