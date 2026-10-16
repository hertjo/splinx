"""Splinx from Python: a control-protocol client and a figure-drawing API.

    from splinx import draw as sx
    sx.frames("wave", 24, 300, 160, lambda k: sx.poly(points(k), stroke="#0500b5", width=1.5), workers=4)

See README.md.
"""
from .client import SplinxError, Pending, Session, find_cli

__all__ = ["SplinxError", "Pending", "Session", "find_cli"]
__version__ = "0.1.0"
