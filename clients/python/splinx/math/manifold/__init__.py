"""Pack ``splinx.math.manifold``: differential forms and manifolds on the lecture palette — oriented areas and
volumes, covector fields as strokes, 2-forms as signed tiles, pullbacks of grids by smooth maps (cells shaded by
the Jacobian, fold curves), circulations around shrinking cells; more to come (bumps and partitions of unity,
charts and atlases, surfaces, Stokes).

Reach it as ``import splinx.math.manifold as mf`` or ``sm.manifold``; every name is also ``sx.<name>``, and
``sx.help("math-manifold")`` lists them. Pure numpy, imported only when first used. Signs follow the math theme:
``pos`` (sky by default) for positive orientation, ``neg`` (violet) for negative.
"""
from .forms import *  # noqa: F401,F403
from . import forms

__all__ = list(forms.__all__)
