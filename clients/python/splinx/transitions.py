"""Moved to :mod:`splinx.anim.timeline`; this name keeps working (it is that module)."""
import sys

from .anim import timeline as _module

sys.modules[__name__] = _module
