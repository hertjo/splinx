# Examples for splinx.chem.proteins. The structures are the ones shipped with the source tree's tests
# (clients/python/tests/data); chem.protein("1UBQ") fetches the same entries from the PDB.

# %% protein
from pathlib import Path

import splinx
from splinx import chem
from splinx import draw as sx

DATA = Path(splinx.__file__).parents[1] / "tests" / "data"
p = chem.protein(str(DATA / "1ubq.cif.gz"))         # ubiquitin; chem.protein("1UBQ") reads the same entry

with sx.doc("chem-protein", 360, 360):
    sx.rect(0, 0, 360, 360, fill="#08072A", stroke=None)
    p.draw(20, 40, 320, color="ss")
    sx.text(f"Ubiquitin (1UBQ): {len(p)} residues, chains {', '.join(p.chains)}", 20, 26, 11, "#ECE9FF")

# %% Protein
from pathlib import Path

import splinx
from splinx import chem
from splinx import draw as sx

DATA = Path(splinx.__file__).parents[1] / "tests" / "data"
atoms, ss_records, info = chem.read_structure(str(DATA / "1ubq.cif.gz"))
p = chem.Protein(atoms, ss_records, info, name="ubiquitin")   # what chem.protein builds from a file

helix = p.select("helix")                                       # atom indices, from the selection language
lys48 = p.residue("A", 48)                                      # residue index of Lys48
COL = {"H": "#1EAAF3", "G": "#1EAAF3", "E": "#9C9AE8", "C": "#3A3870"}

with sx.doc("chem-protein-class", 420, 400):
    sx.rect(0, 0, 420, 400, fill="#08072A", stroke=None)
    # lint-ok: the Lys48 label sits on the dark ground beside its sticks, inside the cartoon's bounding box only
    p.draw(50, 30, 320, highlight=[lys48], highlight_sticks=True, labels=[lys48])
    sx.text("secondary structure per residue (p.ss)", 20, 362, 9, "#9C9AE8")
    w = 380 / len(p)
    for i, c in enumerate(p.ss):
        sx.rect(20 + i * w, 370, w, 12, fill=COL[c], stroke=None)
    sx.text(f"{p.label(lys48)} highlighted; {len(p.residues_of(helix))} residues in helices", 20, 22, 10, "#ECE9FF")

# %% read_structure
from collections import Counter
from pathlib import Path

import splinx
from splinx import chem
from splinx import draw as sx

DATA = Path(splinx.__file__).parents[1] / "tests" / "data"
atoms, ss_records, info = chem.read_structure(str(DATA / "1l2y.pdb.gz"))   # Trp-cage, an NMR structure: model 1
count = Counter(atoms["element"])

with sx.doc("chem-read-structure", 360, 220):
    sx.text(f"Atoms of 1L2Y by element ({len(atoms['element'])} in all)", 20, 24, 12, "#16143C")
    top = max(count.values())
    for i, (el, n) in enumerate(sorted(count.items(), key=lambda kv: -kv[1])):
        h = 140 * n / top
        sx.rect(40 + i * 70, 190 - h, 44, h, fill="#3B5BDB", stroke=None)
        sx.text(el, 62 + i * 70, 206, 11, "#16143C", "center")
        sx.text(str(n), 62 + i * 70, 184 - h, 9, "#16143C", "center")

# %% Ligand
from pathlib import Path

import splinx
from splinx import chem
from splinx import draw as sx

DATA = Path(splinx.__file__).parents[1] / "tests" / "data"
p = chem.protein(str(DATA / "1hsg.cif.gz"))          # HIV-1 protease with the drug indinavir (MK1)
drug = p.ligands[0]                                  # a Ligand: name, chain, number, atoms, molecule

with sx.doc("chem-ligand", 560, 300):
    sx.rect(0, 0, 560, 300, fill="#08072A", stroke=None)
    p.draw(10, 30, 260, color="chain", ligands=[drug], sticks=p.pocket(drug), atom_color="palette")
    drug.molecule.draw(290, 30, 260, camera=sx.Camera(-60, 25))
    sx.text("the dimer, the drug and its pocket", 20, 22, 10, "#ECE9FF")
    sx.text(f"Ligand {drug.name}, chain {drug.chain}, number {drug.number}: {len(drug.atoms)} atoms", 300, 22, 10,
            "#ECE9FF")
