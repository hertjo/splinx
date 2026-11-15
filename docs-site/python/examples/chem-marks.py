# Examples for splinx.chem.marks. Trp-cage (1L2Y) is the structure shipped with the source tree's tests
# (clients/python/tests/data).

# %% Marks
from pathlib import Path

import numpy as np

import splinx
from splinx import chem
from splinx import draw as sx

DATA = Path(splinx.__file__).parents[1] / "tests" / "data"
p = chem.protein(str(DATA / "1l2y.pdb.gz"))           # Trp-cage; chem.protein("1L2Y") fetches the same entry

world = chem.World(background="#08072A", fog=(1e6, 2e6))
item = world.add(p, opacity=0.8)
marks = world.add_marks(follow=item)                   # a Marks layer in the protein's own coordinates
# residues 4 or more apart with Cα closer than 7 Å: dashed lines; Trp6's Cα: a glowing dot
d = np.linalg.norm(p.ca[:, None] - p.ca[None], axis=2)
i, j = np.nonzero((d < 7.0) & (np.subtract.outer(np.arange(len(p)), np.arange(len(p))) <= -4))
marks.clear()
marks.lines(p.ca[i], p.ca[j], color="#C9C6FF", width=0.12, dash=(0.45, 0.35), opacity=0.9)
marks.dots(p.ca[[5]], radius=0.8, color="#ECE9FF", halo=1.0)

with sx.doc("chem-marks", 360, 320):
    sx.rect(0, 0, 360, 320, fill="#08072A", stroke=None)
    world.draw(0, 30, 360, 290, chem.Eye(tuple(p.ca.mean(0)), -70, 20, 16.0))
    sx.text(f"{len(i)} close Cα pairs as dashes, Trp6 as a dot", 20, 22, 11, "#ECE9FF")
