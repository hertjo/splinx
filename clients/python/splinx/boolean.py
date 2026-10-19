"""Moved to :mod:`splinx.geo.booleans`; this name keeps working (it is that module)."""
import sys

from .geo import booleans as _module

sys.modules[__name__] = _module
