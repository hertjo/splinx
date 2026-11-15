# Examples for splinx.chem.funnel. Trp-cage (1L2Y) is the structure shipped with the source tree's tests
# (clients/python/tests/data); chem.protein("1L2Y") fetches the same entry.

# %% FoldFunnel
from pathlib import Path

import splinx
from splinx import chem
from splinx import draw as sx

DATA = Path(splinx.__file__).parents[1] / "tests" / "data"
f = chem.fold(chem.protein(str(DATA / "1l2y.pdb.gz")), frames=60)
BG = "#08072A"
fun = chem.FoldFunnel(f, grid=30)               # energies of the frames, kernel-smoothed over (Q, RMSD)

with sx.doc("chem-fold-funnel", 480, 330):
    sx.rect(0, 0, 480, 330, fill=BG, stroke=None)
    # lint-ok: FoldFunnel.draw paints its far RMSD axis under the surface (3D occlusion in the library); every view hides one axis
    fun.draw(0, 30, 480, 300, len(f) - 1, az=-70, el=28, zoom=1.5)   # surface, path, state now
    sx.text("energy over (Q, RMSD) of a Trp-cage folding run", 20, 24, 11, "#ECE9FF")
