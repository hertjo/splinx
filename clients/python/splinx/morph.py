"""Moved to :mod:`splinx.anim.morphs`; this name keeps working (it is that module)."""
import sys

from .anim import morphs as _module

sys.modules[__name__] = _module
