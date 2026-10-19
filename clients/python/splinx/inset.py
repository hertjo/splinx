"""Moved to :mod:`splinx.anim.insets`; this name keeps working (it is that module)."""
import sys

from .anim import insets as _module

sys.modules[__name__] = _module
