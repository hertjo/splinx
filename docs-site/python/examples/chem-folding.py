# Examples for splinx.chem.folding. Trp-cage (1L2Y, 20 residues) is the structure shipped with the source tree's
# tests (clients/python/tests/data); chem.protein("1L2Y") fetches the same entry. A short run (60 frames) folds it
# in a few seconds.

# %% fold
from pathlib import Path

import numpy as np

import splinx
from splinx import chem
from splinx import draw as sx

DATA = Path(splinx.__file__).parents[1] / "tests" / "data"
f = chem.fold(chem.protein(str(DATA / "1l2y.pdb.gz")), frames=60)   # random coil → native, Cα Gō model

with sx.doc("chem-fold", 600, 250):
    sx.rect(0, 0, 600, 250, fill="#08072A", stroke=None)
    for j, k in enumerate([0, len(f) // 2, len(f) - 1]):
        world = chem.World(background="#08072A", fog=(1e6, 2e6))
        item = world.add(f)
        item.show(k / (len(f) - 1))
        X = item.frames[k]
        reach = float(np.percentile(np.linalg.norm(X - X.mean(0), axis=1), 95))
        world.draw(200 * j, 30, 200, 190, chem.Eye(tuple(X.mean(0)), -90, 15, 80 / (reach + 2)))
        sx.text(f"frame {k}   Q = {f.q[k]:.2f}", 100 + 200 * j, 236, 10, "#ECE9FF", "center")
    sx.text("Trp-cage folding from a random coil", 20, 22, 11, "#ECE9FF")

# %% Folding
from pathlib import Path

import numpy as np

import splinx
from splinx import chem
from splinx import draw as sx

DATA = Path(splinx.__file__).parents[1] / "tests" / "data"
f = chem.fold(chem.protein(str(DATA / "1l2y.pdb.gz")), frames=60)   # a Folding

held = f.contacts_held()          # (frames, contacts): is each native contact made?
W, H = 520, 280
with sx.doc("chem-folding", W, H):
    sx.text(f"A Folding: {len(f)} frames, {len(f.native)} residues, folded from frame {f.folded}", 20, 22, 11,
            "#16143C")
    t = np.linspace(40, 300, len(f))
    sx.polyline(np.c_[t, 140 - 90 * f.q], stroke="#3B5BDB", width=1.6)
    sx.polyline(np.c_[t, 140 - 90 * f.rmsd / f.rmsd.max()], stroke="#E8590C", width=1.2)
    sx.line(t[f.folded], 46, t[f.folded], 140, stroke="#6C6A8E", width=0.8, dash=[3, 3])
    sx.text("Q (native contacts)", 40, 160, 9, "#3B5BDB")
    sx.text("RMSD to native", 160, 160, 9, "#E8590C")
    cw, ch = 180 / len(f), 180 / held.shape[1]
    for c in range(held.shape[1]):
        for k in np.flatnonzero(held[:, c] > 0.5):
            sx.rect(320 + k * cw, 60 + c * ch, cw + 0.2, ch * 0.9, fill="#3B5BDB", stroke=None)
    sx.rect(320, 60, 180, 180, fill=None, stroke="#6C6A8E", width=0.6)
    sx.text("contacts_held(): contact × frame", 320, 254, 9, "#16143C")

# %% FoldHBonds
from pathlib import Path

import numpy as np

import splinx
from splinx import chem
from splinx import draw as sx

DATA = Path(splinx.__file__).parents[1] / "tests" / "data"
f = chem.fold(chem.protein(str(DATA / "1l2y.pdb.gz")), frames=60)
hb = f.hbonds()                    # FoldHBonds: pairs, kind ("H" helix, "T" turn, "E" sheet), formed per frame

W, H = 460, 60 + 16 * len(hb.pairs)
with sx.doc("chem-fold-hbonds", W, H):
    sx.text("Backbone hydrogen bonds made per frame", 20, 22, 11, "#16143C")
    cw = 340 / len(f)
    for b, ((i, j), kind) in enumerate(zip(hb.pairs, hb.kind)):
        y = 40 + 16 * b
        sx.text(f"{kind}  {i}–{j}", 20, y + 10, 9, "#16143C")
        for k in np.flatnonzero(hb.formed[:, b]):
            sx.rect(100 + k * cw, y, cw + 0.2, 12, fill="#3B5BDB" if kind == "H" else "#E8590C", stroke=None)
    sx.text("frame →", 100, H - 6, 9, "#6C6A8E")
