# Examples for splinx.chem.dynamics. Trp-cage (1L2Y) is the structure shipped with the source tree's tests
# (clients/python/tests/data); chem.protein("1L2Y") fetches the same entry. With no simulation at hand, the
# trajectory is synthesised from a short folding run.

# %% md
from pathlib import Path

import numpy as np

import splinx
from splinx import chem
from splinx import draw as sx

DATA = Path(splinx.__file__).parents[1] / "tests" / "data"
top = str(DATA / "1l2y.pdb.gz")
p = chem.protein(top)
# a stand-in all-atom trajectory: every residue moved with its Cα along a short Gō folding run, written as DCD
f = chem.fold(p, frames=60)
X = np.repeat(p.coords[None].astype(np.float32), len(f), 0)
for r, atoms in enumerate(p.res_atoms):
    X[:, atoms] += (f.ca[:, r] - f.native[r])[:, None]
chem.write_dcd("run.dcd", X)
md = chem.md(top, "run.dcd")          # Q, RMSD, Rg and secondary structure per frame, from the all-atom file

world = chem.World(background="#08072A", fog=(1e6, 2e6))
item = world.add(md, sticks="resn TRP+TYR+PRO")
item.show(1.0)
C = item.frames[-1].mean(0)
with sx.doc("chem-md", 600, 260):
    sx.rect(0, 0, 600, 260, fill="#08072A", stroke=None)
    world.draw(0, 20, 300, 240, chem.Eye(tuple(C), -90, 15, 12.0))
    chem.fold_series(md, "q", 320, 30, 250, 80, len(md) - 1, "#1EAAF3")
    chem.fold_series(md, "rmsd", 320, 150, 250, 80, len(md) - 1, "#6B67EE")

# %% MD
from pathlib import Path

import numpy as np

import splinx
from splinx import chem
from splinx import draw as sx

DATA = Path(splinx.__file__).parents[1] / "tests" / "data"
top = str(DATA / "1l2y.pdb.gz")
p = chem.protein(top)
# a stand-in all-atom trajectory: every residue moved with its Cα along a short Gō folding run, written as DCD
f = chem.fold(p, frames=60)
X = np.repeat(p.coords[None].astype(np.float32), len(f), 0)
for r, atoms in enumerate(p.res_atoms):
    X[:, atoms] += (f.ca[:, r] - f.native[r])[:, None]
chem.write_dcd("run.dcd", X)
md = chem.MD(top, "run.dcd", stride=2)         # every second frame
hb = md.hbonds()                               # the reference's backbone H-bonds, by DSSP energy per frame
trp = md.atoms([0, len(md) - 1], "resn TRP")   # aligned coordinates of Trp6, read on demand: (2, atoms, 3)

with sx.doc("chem-md-class", 460, 220):
    sx.text(f"An MD of {len(md)} frames: radius of gyration and H-bonds made", 20, 20, 11, "#16143C")
    t = np.linspace(30, 430, len(md))
    sx.polyline(np.c_[t, 150 - 8 * (md.rg - md.rg.min())], stroke="#3B5BDB", width=1.6)
    sx.text(f"Rg {md.rg[0]:.1f} → {md.rg[-1]:.1f} Å", 30, 46, 9, "#3B5BDB")
    sx.polyline(np.c_[t, 200 - 3 * hb.formed.sum(1)], stroke="#E8590C", width=1.4)
    sx.text("backbone H-bonds made", 430, 196 - 3 * hb.formed.sum(1)[-1], 9, "#E8590C", "right")
    sx.text(f"Trp6 moved {np.linalg.norm(trp[1] - trp[0], axis=1).mean():.1f} Å on average", 430, 46, 9,
            "#6C6A8E", "right")
