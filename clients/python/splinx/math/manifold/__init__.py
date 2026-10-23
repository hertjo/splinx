"""Pack ``splinx.math.manifold``: differential forms and manifolds on the lecture palette — oriented areas and
volumes, covector fields as strokes, 2-forms as signed tiles, pullbacks of grids by smooth maps (cells shaded by
the Jacobian, fold curves), circulations around shrinking cells; smooth bumps and partitions of unity; charts, atlases and transition
maps; parametrised surfaces and metrics; pictures of Stokes' theorem; flows
dragging forms, homotopies and primitives.

Reach it as ``import splinx.math.manifold as mf`` or ``sm.manifold``; every name is also ``sx.<name>``, and
``sx.help("math-manifold")`` lists them. Pure numpy, imported only when first used. Signs follow the math theme:
``pos`` (sky by default) for positive orientation, ``neg`` (violet) for negative.
"""
from .forms import *  # noqa: F401,F403
from .bump import *  # noqa: F401,F403
from .charts import *  # noqa: F401,F403
from .surfaces import *  # noqa: F401,F403
from .stokes import *  # noqa: F401,F403
from .flows import *  # noqa: F401,F403
from .homotopy import *  # noqa: F401,F403
from . import bump, charts, flows, forms, homotopy, stokes, surfaces

__all__ = (list(forms.__all__) + list(bump.__all__) + list(charts.__all__) + list(surfaces.__all__)
           + list(stokes.__all__) + list(flows.__all__) + list(homotopy.__all__))
