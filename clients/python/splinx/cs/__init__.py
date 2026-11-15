"""Computer science figures, made of syntax-coloured code blocks and graphs with layouts.

The ``splinx.cs`` pack covers the two figures a talk on algorithms or programs needs most: source code set in a
coloured monospace block that can be typed in glyph by glyph, and graphs (networks) whose vertices and edges are
laid out automatically and can glide from one layout to another.

Everything here is also ``sx.<name>`` (``sx.code``, ``sx.Graph``); ``sx.help("cs")`` lists it.
"""
from .codeblock import *  # noqa: F401,F403
from .graphs import Graph  # noqa: F401
from .graphs import layout as graph_layout  # noqa: F401
