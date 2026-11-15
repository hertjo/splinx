"""Differential forms and manifolds for lectures, from oriented areas to Stokes' theorem, curvature and cohomology.

The pack ``splinx.math.manifold`` collects the computations and drawing functions that a course on calculus on
manifolds needs, on the lecture palette of :mod:`splinx.math`. Each module covers one chapter: the numbers are
computed with numpy, and each picture is a drawing function whose stages are animated with ``sx.play``. Signs are
shown the same way throughout, so that a positive orientation, a positive Jacobian and a positive form all share
one colour.

The modules:

- :mod:`~splinx.math.manifold.forms`: oriented areas, covector fields as strokes, 2-forms as signed tiles,
  pullbacks of grids by smooth maps (cells shaded by the Jacobian, fold curves) and circulations around shrinking
  cells.
- :mod:`~splinx.math.manifold.bump`: smooth bumps and partitions of unity.
- :mod:`~splinx.math.manifold.charts`: charts, atlases and transition maps.
- :mod:`~splinx.math.manifold.surfaces`: parametrised surfaces and Riemannian metrics.
- :mod:`~splinx.math.manifold.stokes`: pictures of Stokes' theorem.
- :mod:`~splinx.math.manifold.flows`: flows dragging forms, and the Lie derivative.
- :mod:`~splinx.math.manifold.homotopy`: homotopies and primitives of closed forms.
- :mod:`~splinx.math.manifold.gauss`: curvature and the Gauss map.
- :mod:`~splinx.math.manifold.degree`: degrees of circle maps.
- :mod:`~splinx.math.manifold.moser`: Moser's isotopy on the flat torus.
- :mod:`~splinx.math.manifold.cohomology`: diagrams, diagram chases and integration along the fibre.

Reach it as ``import splinx.math.manifold as mf`` or ``sm.manifold``; every name is also ``sx.<name>``, and
``sx.help("math-manifold")`` lists them. Pure numpy, imported only when first used. Signs follow the math theme:
``pos`` (sky by default) for positive orientation, ``neg`` (violet) for negative."""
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
