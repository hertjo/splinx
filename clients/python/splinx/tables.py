"""Moved to :mod:`splinx.plot.tables`; this name keeps working (it is that module)."""
import sys

from .plot import tables as _module

sys.modules[__name__] = _module
