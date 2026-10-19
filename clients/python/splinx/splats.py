"""Moved to :mod:`splinx.three.gaussians`; this name keeps working (it is that module)."""
import sys

from .three import gaussians as _module

sys.modules[__name__] = _module
