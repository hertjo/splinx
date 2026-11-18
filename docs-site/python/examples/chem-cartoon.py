# Examples for splinx.chem.cartoon. The structures are the ones shipped with the source tree's tests
# (clients/python/tests/data); chem.protein("1UBQ") fetches the same entries from the PDB.

# %% ProteinItem
from pathlib import Path

import splinx
from splinx import chem
from splinx import draw as sx

DATA = Path(splinx.__file__).parents[1] / "tests" / "data"
p = chem.protein(str(DATA / "1ubq.cif.gz"))

world = chem.World(background="#08072A", fog=(1e6, 2e6))
grown = world.add(p, at=(-22, 0, 0))                   # a ProteinItem: change at, turn, upto, opacity per frame
grown.upto = 40                                        # the cartoon grown from the N terminus to residue 40
whole = chem.ProteinItem(p, at=(22, 0, 0), color="rainbow")
world.proteins.append(whole)                           # what world.add does with the item it makes

with sx.doc("chem-protein-item", 560, 300):
    sx.rect(0, 0, 560, 300, fill="#08072A", stroke=None)
    world.draw(0, 20, 560, 280, chem.Eye(tuple(p.ca.mean(0)), -80, 15, 5.5))
    sx.text("upto = 40", 140, 26, 11, "#ECE9FF", "center")
    sx.text("the whole chain, rainbow N to C", 420, 26, 11, "#ECE9FF", "center")

# %% cartoon_colors
from pathlib import Path

import splinx
from splinx import chem
from splinx import draw as sx

DATA = Path(splinx.__file__).parents[1] / "tests" / "data"
p = chem.protein(str(DATA / "1ubq.cif.gz"))

with sx.doc("chem-cartoon-colors", 600, 260):
    sx.rect(0, 0, 600, 260, fill="#08072A", stroke=None)
    for j, scheme in enumerate(["ss", "rainbow", "hydropathy"]):
        rgb = chem.cartoon_colors(p, scheme)            # (residues, 3) RGB in 0–1
        x0 = 10 + 200 * j
        p.draw(x0, 20, 180, color=scheme)
        w = 170 / len(p)
        for i, c in enumerate(rgb):
            sx.rect(x0 + 5 + i * w, 210, w + 0.3, 14, fill="#%02X%02X%02X" % tuple(int(v) for v in c), stroke=None)
        sx.text(f'"{scheme}"', x0 + 90, 244, 11, "#ECE9FF", "center")

# %% hydropathy_colors
from pathlib import Path

import splinx
from splinx import chem
from splinx import draw as sx

DATA = Path(splinx.__file__).parents[1] / "tests" / "data"
p = chem.protein(str(DATA / "1ubq.cif.gz"))
h = p.hydropathy()                                     # Kyte–Doolittle value per residue
rgb = chem.hydropathy_colors(h)                        # polar sky → hydrophobic violet

with sx.doc("chem-hydropathy-colors", 560, 220):
    sx.rect(0, 0, 560, 220, fill="#08072A", stroke=None)
    sx.text("Ubiquitin hydropathy per residue (Kyte–Doolittle)", 20, 24, 11, "#ECE9FF")
    y0, w = 120, 440 / len(p)
    sx.line(100, y0, 540, y0, stroke="#5C5AD6", width=0.6)
    for i, (v, c) in enumerate(zip(h, rgb)):
        col = "#%02X%02X%02X" % tuple(int(x) for x in c)
        sx.rect(100 + i * w, min(y0, y0 - 18 * v), w * 0.8, abs(18 * v), fill=col, stroke=None)
    sx.text("hydrophobic", 20, 60, 9, "#6B67EE")
    sx.text("polar", 20, 185, 9, "#1EAAF3")

# %% Ribbon
from pathlib import Path

import splinx
from splinx import chem
from splinx import draw as sx
from splinx.chem.cartoon import Ribbon

DATA = Path(splinx.__file__).parents[1] / "tests" / "data"
p = chem.protein(str(DATA / "1ubq.cif.gz"))
coarse, fine = Ribbon(p, S=3, K=6), Ribbon(p, S=8, K=12)     # the cartoon's mesh at two levels of detail
with sx.doc("chem-ribbon", 420, 90):
    for k, (r, name) in enumerate([(coarse, "S = 3, K = 6"), (fine, "S = 8, K = 12")]):
        sx.text(f"{name}: {len(r.V)} vertices, {len(r.F)} triangles", 20, 35 + 30 * k, 11)
