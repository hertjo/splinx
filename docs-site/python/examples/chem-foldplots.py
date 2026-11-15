# Examples for splinx.chem.foldplots: panels that follow a folding frame by frame. Trp-cage (1L2Y) is the
# structure shipped with the source tree's tests (clients/python/tests/data); chem.protein("1L2Y") fetches the same
# entry.

# %% fold_series
from pathlib import Path

import splinx
from splinx import chem
from splinx import draw as sx

DATA = Path(splinx.__file__).parents[1] / "tests" / "data"
f = chem.fold(chem.protein(str(DATA / "1l2y.pdb.gz")), frames=60)
BG = "#08072A"
k = 45                                           # the frame shown: the rest of the curve faint

with sx.doc("chem-fold-series", 360, 230):
    sx.rect(0, 0, 360, 230, fill=BG, stroke=None)
    chem.fold_series(f, "q", 30, 30, 300, 70, k, "#1EAAF3")
    chem.fold_series(f, "rmsd", 30, 130, 300, 70, k, "#6B67EE")

# %% contact_map
from pathlib import Path

import splinx
from splinx import chem
from splinx import draw as sx

DATA = Path(splinx.__file__).parents[1] / "tests" / "data"
f = chem.fold(chem.protein(str(DATA / "1l2y.pdb.gz")), frames=60)
BG = "#08072A"

with sx.doc("chem-contact-map", 420, 240):
    sx.rect(0, 0, 420, 240, fill=BG, stroke=None)
    chem.contact_map(f, 30, 40, 160, 20, title="frame 20")    # below the diagonal: the native contacts
    chem.contact_map(f, 230, 40, 160, 59, title="frame 59")   # above it: those formed at frame k

# %% fold_landscape
from pathlib import Path

import splinx
from splinx import chem
from splinx import draw as sx

DATA = Path(splinx.__file__).parents[1] / "tests" / "data"
f = chem.fold(chem.protein(str(DATA / "1l2y.pdb.gz")), frames=60)
BG = "#08072A"

with sx.doc("chem-fold-landscape", 300, 260):
    sx.rect(0, 0, 300, 260, fill=BG, stroke=None)
    chem.fold_landscape(f, 40, 40, 220, 190, 50, trail=30)    # energy against Q, the last 30 frames as a path

# %% nucleus_strip
from pathlib import Path

import splinx
from splinx import chem
from splinx import draw as sx

DATA = Path(splinx.__file__).parents[1] / "tests" / "data"
f = chem.fold(chem.protein(str(DATA / "1l2y.pdb.gz")), frames=60)
BG = "#08072A"

with sx.doc("chem-nucleus-strip", 360, 100):
    sx.rect(0, 0, 360, 100, fill=BG, stroke=None)
    chem.nucleus_strip(f, 30, 40, 300)                         # one bar per residue, N → C
