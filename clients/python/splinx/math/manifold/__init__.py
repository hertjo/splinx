"""Pack ``splinx.math.manifold``: differential forms and manifolds on the lecture palette — oriented areas and
volumes, covector fields as strokes, 2-forms as signed tiles, pullbacks of grids by smooth maps (cells shaded by
the Jacobian, fold curves), circulations around shrinking cells; smooth bumps and partitions of unity; charts, atlases and transition
maps; parametrised surfaces and metrics; pictures of Stokes' theorem; flows
dragging forms, homotopies and primitives; curvature,
the Gauss map and degrees of circle maps; Moser's isotopy
on the flat torus; diagrams and diagram chases, integration along the fibre.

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
from .gauss import *  # noqa: F401,F403
from .degree import *  # noqa: F401,F403
from .moser import *  # noqa: F401,F403
from .cohomology import *  # noqa: F401,F403
from . import bump, charts, cohomology, degree, flows, forms, gauss, homotopy, moser, stokes, surfaces

__all__ = (list(forms.__all__) + list(bump.__all__) + list(charts.__all__) + list(surfaces.__all__)
           + list(stokes.__all__) + list(flows.__all__) + list(homotopy.__all__) + list(gauss.__all__)
           + list(degree.__all__) + list(moser.__all__) + list(cohomology.__all__))
