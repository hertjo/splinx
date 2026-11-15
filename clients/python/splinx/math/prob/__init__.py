"""The probability and transport pack, with measures, optimal transport, simplices, diffusion, flow matching and
bridges.

This pack draws probability in the dark lecture palette. Measures (point clouds and Gaussian mixtures with exact
scores), densities as vector iso-bands, particles and trails, and seeded random streams form its base; optimal
transport, transport on graphs and simplices, stochastic equations, diffusion models, flow matching and bridges
build on them. Use it for figures and animations of papers, lectures and explainer videos about these subjects.

Reach it as ``import splinx.math.prob as sp`` or ``sm.prob``; every name is also ``sx.<name>``, and
``sx.help("math-prob")`` lists them. It is pure numpy and imported only when first used. Each class keeps the time
convention of its own field and says so in its docstring."""
from ._rng import *  # noqa: F401,F403
from .measures import *  # noqa: F401,F403
from .bands import *  # noqa: F401,F403
from .ot import *  # noqa: F401,F403
from .otviz import *  # noqa: F401,F403
from .graphs import *  # noqa: F401,F403
from .fluxes import *  # noqa: F401,F403
from .simplex import *  # noqa: F401,F403
from .dbtm import *  # noqa: F401,F403
from .sde import *  # noqa: F401,F403
from .catdiff import *  # noqa: F401,F403
from .diffusion import *  # noqa: F401,F403
from .flowmatch import *  # noqa: F401,F403
from .bridge import *  # noqa: F401,F403
from . import _rng, bands, bridge, catdiff, dbtm, diffusion, flowmatch, fluxes, graphs, measures, ot, otviz, sde, simplex

__all__ = (_rng.__all__ + measures.__all__ + bands.__all__ + ot.__all__ + otviz.__all__ + graphs.__all__
           + fluxes.__all__ + simplex.__all__ + dbtm.__all__ + sde.__all__ + catdiff.__all__ + diffusion.__all__ + flowmatch.__all__ + bridge.__all__)
