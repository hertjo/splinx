"""Pack ``splinx.geo``: geometry — regular polygons, stars, ellipses, arcs, sectors and rings, angle marks, and
exact boolean operations (union, intersection, difference, exclusion). Warps and homotopies of drawings are
animations (``sx.Warp``, ``sx.ApplyMatrix``, ``sx.ApplyComplex``, ``sx.Homotopy`` in ``splinx.anim``).

Everything here is also ``sx.<name>``; ``sx.help("geo")`` lists it.
"""
from .booleans import *  # noqa: F401,F403
from .shapes import *  # noqa: F401,F403
