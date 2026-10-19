"""Moved to :mod:`splinx.geo.shapes`; this name keeps working (it is that module)."""
import sys

from .geo import shapes as _module

sys.modules[__name__] = _module
