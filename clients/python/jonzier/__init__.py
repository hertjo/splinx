"""Jonziér from Python: a control-protocol client and a figure-drawing API.

    from jonzier import draw as jz
    jz.frames("wave", 24, 300, 160, lambda k: jz.poly(points(k), stroke="#0500b5", width=1.5), workers=4)

See README.md.
"""
from .client import JonzierError, Pending, Session, find_cli

__all__ = ["JonzierError", "Pending", "Session", "find_cli"]
__version__ = "0.1.0"
