"""Moved to :mod:`splinx.plot.charts`; this name keeps working (it is that module)."""
import sys

from .plot import charts as _module

sys.modules[__name__] = _module
