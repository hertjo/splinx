"""Pack ``splinx.plot``: plots beyond ``sx.Plot`` — number lines, polar and complex planes, implicit curves, cut
axes, colour bars and nice ticks, matrices and tables, filled iso-bands and a vectorised quiver.

Everything here is also ``sx.<name>`` (``Plot.polar``, ``Plot.implicit``, ``Plot.complex_plane`` are methods of
``sx.Plot``); ``sx.help("plot")`` lists it.
"""
from .axes import *  # noqa: F401,F403
from .charts import *  # noqa: F401,F403
from .tables import *  # noqa: F401,F403
from .fields import *  # noqa: F401,F403
