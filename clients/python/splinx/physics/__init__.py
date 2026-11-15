"""Vector fields and physical simulations for explainers, from stream lines to particles, cloth, gases and liquids.

The ``splinx.physics`` pack draws vector fields (arrows of a field, evenly spaced stream lines, and a flow running
along them) and runs simulations (particles, cloth, a gas, gravitating bodies, a double pendulum, a flock, a 2D
liquid) whose history is kept, so any frame can be drawn without simulating again. The fields draw into the plot
windows of ``splinx.plot``.

Everything here is also ``sx.<name>`` (``sx.vector_field``, ``sx.Flow``, ``Plot.streamlines``); ``sx.help("physics")``
lists it.
"""
from .flows import *  # noqa: F401,F403
from .sim import *  # noqa: F401,F403
