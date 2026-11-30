"""Splinx from Python: a control-protocol client and a figure-drawing API.

    from splinx import draw as sx
    sx.frames("wave", 24, 300, 160, lambda k: sx.poly(points(k), stroke="#0500b5", width=1.5), workers=4)

See README.md.
"""
from .client import SplinxError, Pending, Session, find_cli

__all__ = ["SplinxError", "Pending", "Session", "find_cli"]
__version__ = "0.4.0"

# a script the app started ends when the app (or uv) is gone: never an orphan busy for hours
from . import _watchdog as _wd  # noqa: E402

_wd.start()

# The packs (subpackages), imported when first used: ``splinx.plot.NumberLine`` works after ``import splinx``.
PACKS = ("anim", "plot", "geo", "three", "cs", "physics", "chem", "math", "deck")


def __getattr__(name):
    if name in PACKS or name == "draw":
        import importlib
        return importlib.import_module(f"{__name__}.{name}")
    raise AttributeError(f"module {__name__!r} has no attribute {name!r}")
