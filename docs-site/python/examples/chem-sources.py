# Examples for splinx.chem.sources. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% example
from splinx import chem
from splinx import draw as sx

# bundled molecules: 3D conformers with bond orders and charges, no download needed
names = ["water", "benzene", "caffeine", "acetic acid"]
with sx.doc("chem-sources-example", 560, 170):
    for i, name in enumerate(names):
        m = chem.example(name)
        chem.draw(m, 10 + 137 * i, 10, 125, camera=sx.Camera(-60, 35))
        sx.text(f"{name}  ·  {m.formula()}", 72 + 137 * i, 155, 9.5, anchor="center", color="#16143C")

# %% molecule
from pathlib import Path

import splinx
from splinx import chem
from splinx import draw as sx

# by name (bundled molecules need no network) or from a file: here an SDF from the source tree's test data
data = Path(splinx.__file__).parents[1] / "tests" / "data"
by_name = chem.molecule("ethyl acetate")
from_file = chem.molecule(str(data / "maleic-anhydride.sdf"))
with sx.doc("chem-sources-molecule", 440, 200):
    for i, (m, how) in enumerate([(by_name, 'molecule("ethyl acetate")'),
                                  (from_file, 'molecule("maleic-anhydride.sdf")')]):
        chem.draw(m, 20 + 210 * i, 10, 170, camera=sx.Camera(-70, 30))
        sx.text(how, 105 + 210 * i, 188, 9, anchor="center", color="#16143C", font="JetBrains Mono")
