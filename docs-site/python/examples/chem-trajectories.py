# Examples for splinx.chem.trajectories. The ethane scan is a file shipped with the source tree's tests
# (clients/python/tests/data).

# %% trajectory
from pathlib import Path

import splinx
from splinx import chem
from splinx import draw as sx

DATA = Path(splinx.__file__).parents[1] / "tests" / "data"
tr = chem.trajectory(str(DATA / "ethane-rotation.xyz"), align=True)   # a scan of ethane's C–C torsion

sx.background("#08072A")
tr.place(10, 10, 220, camera=sx.Camera(-90, 10))
sx.play(tr, duration=3, ease="linear")
sx.Anim("chem-trajectory", 240, 240, fps=24).mp4()

# %% Trajectory
import numpy as np

from splinx import chem
from splinx import draw as sx

# water's symmetric stretch, made by hand: the hydrogens move in and out along their bonds
O, H1, H2 = np.array([0, 0, 0.0]), np.array([0.76, 0.59, 0]), np.array([-0.76, 0.59, 0])
s = 1 + 0.25 * np.sin(np.linspace(0, 2 * np.pi, 16, endpoint=False))
frames = np.stack([np.stack([O, H1 * k, H2 * k]) for k in s])
tr = chem.Trajectory(["O", "H", "H"], frames, bonds=[[0, 1], [0, 2]], loop=True)

with sx.doc("chem-trajectory-class", 520, 150):
    sx.rect(0, 0, 520, 150, fill="#08072A", stroke=None)
    for j, u in enumerate(np.linspace(0, 0.75, 4)):
        tr.at(u).draw(10 + 125 * j, 10, 120, extent=tr.extent(), camera=sx.Camera(-90, 89))   # u in [0, 1]
        sx.text(f"u = {u:.2f}", 70 + 125 * j, 138, 9, "#ECE9FF", "center")
