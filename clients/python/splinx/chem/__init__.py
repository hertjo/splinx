"""Pack ``splinx.chem``: molecules — any molecule by name, PubChem CID or SMILES (bundled examples, a disk cache,
then PubChem), XYZ / SDF / MOL / PDB files, selections, 3D drawings (ball and stick, space filling, sticks,
wireframe), 2D structure drawings (skeletal, structural) and the 2D drawing unfolding into 3D (``Unfold``)::

    from splinx import chem
    m = chem.molecule("caffeine")
    chem.draw(m, 20, 20, 200, highlight=m.select("N"))

``sx.molecule``, ``sx.Molecule``, ``sx.Unfold`` and the readers are ``sx.<name>`` too; ``sx.help("chem")`` lists
the pack.
"""
from .structures import *  # noqa: F401,F403
from .sources import *  # noqa: F401,F403
from .render import *  # noqa: F401,F403
from .unfold import *  # noqa: F401,F403
