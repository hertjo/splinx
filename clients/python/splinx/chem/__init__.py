r"""The chemistry pack, with molecules, reaction schemes, mechanisms, surfaces, orbitals, proteins and trajectories.

``splinx.chem`` brings molecules and their behaviour into figures, slides and explainer videos. It fetches any
molecule by name, PubChem CID or SMILES (from bundled examples, a disk cache, then PubChem) or reads XYZ, SDF,
MOL and PDB files, and draws it in 3D or as a 2D structure. The submodules below cover schemes and mechanisms,
fields around molecules, proteins and their folding, and simulations played back as trajectories; everything
listed here is importable from ``splinx.chem`` directly::

    from splinx import chem
    m = chem.molecule("caffeine")
    chem.draw(m, 20, 20, 200, highlight=m.select("N"))
    chem.reaction("butadiene + ethylene -> cyclohexene", above="Δ").draw(20, 240, 400)

What the pack contains:

* Molecules and selections (:class:`Molecule`, :func:`molecule`), drawn in 3D as ball and stick, space filling,
  sticks or wireframe, or as 2D structure drawings, skeletal or structural (:func:`draw`). ``drawing`` places a
  molecule the way reaction schemes draw it, with lone pairs and charges.
* The 2D drawing unfolding into 3D (``Unfold``, and ``Unfold.from_drawing`` starting from exactly a drawing on
  screen).
* Reaction schemes (``reaction``), curly-arrow mechanisms (``curly``, ``textbook``), and many molecules in one 3D
  space seen through a moving eye (``World``, ``Eye``), with reactions happening in 3D atom for atom
  (``reaction3d``).
* Trajectories (``trajectory``: multi-frame XYZ, PDB and SDF files and MD files, DCD, XTC and TRR with a
  topology, played smoothly, aligned and smoothed; ``open_trajectory`` for lazy frame access; ``md`` for a
  simulation with its observables and the folding visuals).
* Surfaces (``surface``: van der Waals, solvent accessible, promolecular density; ``cube`` for .cube files) and
  orbitals (``orbital`` for hydrogen-like orbitals, ``huckel`` for Hückel $\pi$ orbitals).
* Proteins (``protein``: from the PDB by ID or from mmCIF and PDB files, with chains, ligands, secondary
  structure and selections), their cartoons and their folding.

``sx.molecule``, ``sx.Molecule``, ``sx.Unfold`` and the readers are available as ``sx.<name>`` too;
``sx.help("chem")`` lists the pack.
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
