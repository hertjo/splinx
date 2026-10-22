"""Pack ``splinx.chem``: molecules — any molecule by name, PubChem CID or SMILES (bundled examples, a disk cache,
then PubChem), XYZ / SDF / MOL / PDB files, selections, 3D drawings (ball and stick, space filling, sticks,
wireframe), 2D structure drawings (skeletal, structural; ``drawing``: placed the way reaction schemes draw them,
with lone pairs and charges), the 2D drawing unfolding into 3D (``Unfold``, ``Unfold.from_drawing``: from exactly
a drawing on screen), reaction schemes (``reaction``) and many molecules in one 3D space seen through a moving
eye (``World``, ``Eye``), with reactions happening in 3D atom for atom (``reaction3d``), trajectories
(``trajectory``: multi-frame XYZ / PDB / SDF and MD files, DCD / XTC / TRR with a topology, played smoothly,
aligned and smoothed; ``open_trajectory``: lazy frame access; ``md``: a simulation with its observables and the
folding visuals), and
surfaces (``surface``: van der Waals, solvent accessible, promolecular density; ``cube``: Gaussian .cube files),
orbitals (``orbital``: hydrogen-like; ``huckel``: Hückel π orbitals) and proteins (``protein``: from the PDB by ID or
from mmCIF / PDB files, chains, ligands, secondary structure, selections)::

    from splinx import chem
    m = chem.molecule("caffeine")
    chem.draw(m, 20, 20, 200, highlight=m.select("N"))
    chem.reaction("butadiene + ethylene -> cyclohexene", above="Δ").draw(20, 240, 400)

``sx.molecule``, ``sx.Molecule``, ``sx.Unfold`` and the readers are ``sx.<name>`` too; ``sx.help("chem")`` lists
the pack.
"""
from .structures import *  # noqa: F401,F403
from .sources import *  # noqa: F401,F403
from .render import *  # noqa: F401,F403
from .placed import *  # noqa: F401,F403
from .unfold import *  # noqa: F401,F403
from .reactions import *  # noqa: F401,F403
from .mechanism import *  # noqa: F401,F403
from .textbooks import *  # noqa: F401,F403
from .world import *  # noqa: F401,F403
from .react3d import *  # noqa: F401,F403
from .trajectories import *  # noqa: F401,F403
from .mdfiles import *  # noqa: F401,F403
from .surfaces import *  # noqa: F401,F403
from .orbitals import *  # noqa: F401,F403
from .proteins import *  # noqa: F401,F403
from .cartoon import *  # noqa: F401,F403
from .folding import *  # noqa: F401,F403
from .dynamics import *  # noqa: F401,F403
from .foldview import *  # noqa: F401,F403
from .marks import *  # noqa: F401,F403
from .foldtime import *  # noqa: F401,F403
from .funnel import *  # noqa: F401,F403
from .foldplots import *  # noqa: F401,F403
