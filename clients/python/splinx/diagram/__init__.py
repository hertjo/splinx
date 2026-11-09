"""Pack ``splinx.diagram``: Penrose-style diagrams. Declare shapes (with free parameters), the constraints that must
hold and the objectives to make small; an optimiser with exact gradients finds the layout, a different seed gives
another valid one, and the optimiser's path can be played as the diagram settling.

Everything here is also ``sx.<name>`` (``sx.Penrose``). After Penrose (Ye et al., "Penrose: from mathematical notation
to beautiful diagrams", SIGGRAPH 2020): the same model of shapes, constraints, objectives and optimisation, written
for Splinx.
"""
from .core import *  # noqa: F401,F403
from .library import CONSTRAINTS, OBJECTIVES  # noqa: F401
from .lang import PenroseError, penrose  # noqa: F401
