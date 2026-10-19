"""Moved to :mod:`splinx.cs.graphs`; this name keeps working (it is that module)."""
import sys

from .cs import graphs as _module

sys.modules[__name__] = _module
