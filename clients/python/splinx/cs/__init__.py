"""Pack ``splinx.cs``: computer science — syntax-coloured code blocks and graphs (networks) with layouts.

Everything here is also ``sx.<name>`` (``sx.code``, ``sx.Graph``); ``sx.help("cs")`` lists it.
"""
from .codeblock import *  # noqa: F401,F403
from .graphs import Graph  # noqa: F401
from .graphs import layout as graph_layout  # noqa: F401
