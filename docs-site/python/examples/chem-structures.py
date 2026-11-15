# Examples for splinx.chem.structures. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% Molecule
import numpy as np

from splinx import chem
from splinx import draw as sx

# a molecule from elements and coordinates (Å); bonds are inferred from distances, orders given here
co2 = chem.Molecule(["O", "C", "O"], np.array([[-1.16, 0, 0], [0, 0, 0], [1.16, 0, 0]]),
                    bonds=[[0, 1], [1, 2]], orders=[2, 2], name="carbon dioxide")
with sx.doc("chem-structures-Molecule", 420, 170):
    co2.draw(10, 10, 150, camera=sx.Camera(-60, 25))
    co2.draw(170, 10, 150, style="structural")
    sx.text(f"{co2.name}: {co2.formula()}, {len(co2)} atoms, bond orders {co2.orders.tolist()}",
            210, 160, 10, anchor="center", color="#16143C")

# %% Atom
from splinx import chem
from splinx import draw as sx

water = chem.example("water")
with sx.doc("chem-structures-Atom", 420, 170):
    # lint-ok: each atom symbol is printed on its own sphere; the check sees the neighbouring sphere's box
    chem.draw(water, 10, 10, 150, labels="all", camera=sx.Camera(-90, 10))
    for k, a in enumerate(water.atoms):  # each an Atom(index, element, xyz)
        x, y, z = a.xyz
        sx.text(f"{a.index}  {a.element:2s}  ({x:6.3f}, {y:6.3f}, {z:6.3f}) Å", 180, 60 + 24 * k, 10,
                color="#16143C", font="JetBrains Mono")

# %% infer_bonds
import numpy as np

from splinx import chem
from splinx import draw as sx

m = chem.example("methanol")
bonds = chem.infer_bonds(m.elements, m.coords)  # atoms closer than their covalent radii + 0.4 Å
with sx.doc("chem-structures-infer_bonds", 420, 180):
    chem.draw(chem.Molecule(m.elements, m.coords, bonds=bonds), 10, 10, 160, labels="heavy",
              camera=sx.Camera(-60, 30))
    sx.text(f"{len(bonds)} bonds found from distances:", 190, 40, 10, color="#16143C")
    for k, (i, j) in enumerate(bonds):
        d = np.linalg.norm(m.coords[i] - m.coords[j])
        sx.text(f"{m.elements[i]}[{i}] – {m.elements[j]}[{j}]   {d:.2f} Å", 190, 62 + 18 * k, 9.5,
                color="#16143C", font="JetBrains Mono")

# %% read_xyz
from splinx import chem
from splinx import draw as sx

XYZ = """3
water
O   0.000   0.000   0.117
H   0.000   0.757  -0.467
H   0.000  -0.757  -0.467
"""
m = chem.read_xyz(XYZ)  # a path works too; several frames give a list (a trajectory)
with sx.doc("chem-structures-read_xyz", 360, 170):
    chem.draw(m, 10, 10, 150, camera=sx.Camera(0, 10))
    sx.text(XYZ.strip(), 180, 50, 9.5, color="#16143C", font="JetBrains Mono")

# %% read_pdb
from splinx import chem
from splinx import draw as sx

PDB = """HETATM    1  C1  ETY     1       0.000   0.000   0.000  1.00  0.00           C
HETATM    2  C2  ETY     1       1.330   0.000   0.000  1.00  0.00           C
HETATM    3  H1  ETY     1      -0.570   0.920   0.000  1.00  0.00           H
HETATM    4  H2  ETY     1      -0.570  -0.920   0.000  1.00  0.00           H
HETATM    5  H3  ETY     1       1.900   0.920   0.000  1.00  0.00           H
HETATM    6  H4  ETY     1       1.900  -0.920   0.000  1.00  0.00           H
END
"""
m = chem.read_pdb(PDB)  # no CONECT records: bonds come from distances
with sx.doc("chem-structures-read_pdb", 380, 170):
    # lint-ok: each atom symbol is printed on its own sphere; the check sees the neighbouring sphere's box
    chem.draw(m, 10, 10, 150, labels="all", camera=sx.Camera(-90, 40))
    sx.text(f"read_pdb: {m.formula()}", 180, 60, 11, color="#16143C")
    sx.text(f"{len(m)} atoms, {len(m.bonds)} bonds inferred", 180, 80, 10, color="#6C6A8E")

# %% read_sdf
from pathlib import Path

import splinx
from splinx import chem
from splinx import draw as sx

# an SDF keeps the file's bonds and bond orders (here from the source tree's test data)
m = chem.read_sdf(Path(splinx.__file__).parents[1] / "tests" / "data" / "cyclopentadiene.sdf")
with sx.doc("chem-structures-read_sdf", 380, 170):
    chem.draw(m, 10, 10, 150, camera=sx.Camera(-70, 35))
    chem.draw(m, 200, 10, 150, style="skeletal")
    sx.text(f"bond orders: {sorted(set(m.orders.tolist()))}", 190, 160, 9.5, anchor="center", color="#6C6A8E")
