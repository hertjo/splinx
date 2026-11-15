"""The diagram pack, where a layout is found by optimisation from shapes, constraints and objectives.

Instead of placing every shape by hand, you declare the shapes (with free parameters), the constraints that must
hold and the objectives to make small; an optimiser with exact gradients finds the layout. A different seed gives
another valid layout, and the optimiser's path can be played back as the diagram settling. Diagrams can be built in
Python (``sx.Penrose``) or compiled from three short programs, a Domain, a Substance and a Style (``sx.penrose``).

Everything here is also ``sx.<name>``.
"""
from .core import *  # noqa: F401,F403
from .library import CONSTRAINTS, OBJECTIVES  # noqa: F401
from .lang import PenroseError, penrose  # noqa: F401
