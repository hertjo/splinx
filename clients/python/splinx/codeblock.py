"""Moved to :mod:`splinx.cs.codeblock`; this name keeps working (it is that module)."""
import sys

from .cs import codeblock as _module

sys.modules[__name__] = _module
