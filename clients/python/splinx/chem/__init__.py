"""Pack ``splinx.chem``: molecules — any molecule by name, PubChem CID or SMILES (bundled examples, a disk cache,
then PubChem), XYZ / SDF / MOL / PDB files, selections, and 3D drawings (ball and stick, space filling, sticks,
wireframe)::

    from splinx import chem
    m = chem.molecule("caffeine")
    chem.draw(m, 20, 20, 200, highlight=m.select("N"))

``sx.molecule``, ``sx.Molecule`` and the readers are ``sx.<name>`` too; ``sx.help("chem")`` lists the pack.
"""
from .structures import *  # noqa: F401,F403
from .sources import *  # noqa: F401,F403
from .render import *  # noqa: F401,F403
