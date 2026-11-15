# Examples for splinx.chem.unfold. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% Unfold
from splinx import chem
from splinx import draw as sx

U = chem.Unfold(chem.example("caffeine"), 10, 10, 220, camera=sx.Camera(-90, 55))
sx.add(U.flat)                # the skeletal formula holds,
sx.wait(0.4)
sx.play(U, duration=2.0)      # then rises into the 3D molecule
sx.wait(0.4)
sx.Anim("chem-unfold-Unfold", 240, 240, fps=20).mp4()

# %% to_3d
from splinx import chem
from splinx import draw as sx

U = chem.to_3d(chem.example("acetic acid"), 10, 10, 220, camera=sx.Camera(-90, 50))
sx.add(U.flat)
sx.wait(0.3)
sx.play(U, duration=2.0)
sx.wait(0.4)
sx.Anim("chem-unfold-to_3d", 240, 240, fps=20).mp4()

# %% to_2d
from splinx import chem
from splinx import draw as sx

U = chem.to_2d(chem.example("ethyl acetate"), 10, 10, 220)  # the 3D molecule folds flat into its drawing
sx.play(U, duration=2.0)
sx.wait(0.4)
sx.Anim("chem-unfold-to_2d", 240, 240, fps=20).mp4()

# %% align2d
import numpy as np

from splinx import chem
from splinx import draw as sx

# the conformer turned so its heavy atoms lie on its 2D drawing: seen from above, the two match
m = chem.align2d(chem.example("caffeine"))
heavy = m.select("heavy")
xy = m.coords[heavy, :2]
d2 = m.coords2d[heavy]
with sx.doc("chem-unfold-align2d", 420, 220):
    for P, col, r in ((d2, "#C9C6FF", 6), (xy, "#1EAAF3", 3)):
        c = P.mean(0)
        for x, y in P:
            sx.circle(110 + 28 * (x - c[0]), 110 - 28 * (y - c[1]), r, fill=col)
    sx.text("lavender: the 2D drawing", 230, 90, 10, color="#6B67EE")
    sx.text("blue: the 3D atoms, seen from above", 230, 110, 10, color="#1EAAF3")
    sx.text(f"rms gap {np.sqrt(((xy - xy.mean(0) - d2 + d2.mean(0)) ** 2).sum(1).mean()):.2f} Å", 230, 130, 10,
            color="#6C6A8E")
