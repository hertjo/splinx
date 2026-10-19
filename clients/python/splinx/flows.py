"""Moved to :mod:`splinx.physics.flows`; this name keeps working (it is that module)."""
import sys

from .physics import flows as _module

sys.modules[__name__] = _module
