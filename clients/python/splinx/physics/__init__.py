"""Pack ``splinx.physics``: vector fields — arrows of a field, evenly spaced stream lines, and a flow running
along them — and simulations (particles, cloth, a gas, gravitating bodies, a double pendulum, a flock, a 2D liquid).

Everything here is also ``sx.<name>`` (``sx.vector_field``, ``sx.Flow``, ``Plot.streamlines``); ``sx.help("physics")``
lists it.
"""
from .flows import *  # noqa: F401,F403
from .sim import *  # noqa: F401,F403
