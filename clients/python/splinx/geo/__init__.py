"""Plane geometry for figures, with more shapes, angle marks and exact boolean operations on drawings.

The ``splinx.geo`` pack adds the shapes a geometric figure is built from (regular polygons, stars, ellipses, arcs,
sectors and rings, arrows with two heads or a bend, angle marks), exact boolean operations (union,
intersection, difference, exclusion) whose results are shapes like any other, and tangent constructions on the
exact curves: the circles touching two or three shapes (Apollonius), the common tangents of two convex shapes, the
points where curves cross, and curves trimmed back to their crossings. Warps and homotopies of drawings are
animations (``sx.Warp``, ``sx.ApplyMatrix``, ``sx.ApplyComplex``, ``sx.Homotopy`` in ``splinx.anim``).

Everything here is also ``sx.<name>``; ``sx.help("geo")`` lists it.
"""
from .booleans import *  # noqa: F401,F403
from .shapes import *  # noqa: F401,F403
from .tangents import *  # noqa: F401,F403
