"""Number lines, polar grids, implicit curves, colour bars, tables and fields, beyond the basic plot window.

The ``splinx.plot`` pack extends ``sx.Plot`` with the pieces a mathematical figure tends to need around its axes:
number lines, polar and complex planes, implicit curves, cut axes, colour bars and nice ticks, matrices and tables,
filled iso-bands and a vectorised quiver. Reach for it when a plain function graph is not enough; the flow and
particle figures of ``splinx.physics`` draw into the same plot windows.

Everything here is also ``sx.<name>`` (``Plot.polar``, ``Plot.implicit``, ``Plot.complex_plane`` are methods of
``sx.Plot``); ``sx.help("plot")`` lists it.
"""
from .axes import *  # noqa: F401,F403
from .charts import *  # noqa: F401,F403
from .tables import *  # noqa: F401,F403
from .fields import *  # noqa: F401,F403
