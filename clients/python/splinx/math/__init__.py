"""Mathematics drawn on the dark lecture palette, from calculus and linear algebra to complex analysis,
dynamics and number theory.

The pack ``splinx.math`` gathers the figures a mathematics lecture, paper or explainer video needs, computed
numerically and drawn in one consistent palette. It covers adaptive function plots; linear maps
of the plane and of space (grids that never show holes, eigenlines, determinants, basis changes); animated
matrices (row operations, elimination, products, determinants, factorisations, morphs); complex analysis
(conformal grids, domain colouring, the Riemann sphere, Möbius flows, contour integrals); dynamics (the
Mandelbrot set and Julia sets with deep zooms, the logistic map, strange attractors, iterated function systems);
and number theory (prime spirals, times-table circles, the zeta function and its zeros, Gaussian primes,
Euclid's algorithm). Probability and transport live in the subpackage ``splinx.math.prob`` (``sm.prob``, loaded
when first used).

Reach it as ``sx.math`` or ``import splinx.math as sm`` (``from splinx import math`` would shadow the standard
library's ``math`` in your script). Everything here is also ``sx.<name>``; ``sx.help("math")`` lists it. The pack
is pure numpy and is imported only when first used.
"""
if __name__ == "math":
    # Found as the standard library's ``math`` (a script run from inside the splinx folder puts it first on the
    # path): load the real one in its place, so nothing that imports math gets this pack.
    import importlib.machinery as _machinery
    import importlib.util as _util
    import os as _os
    import sys as _sys

    _parent = _os.path.dirname(_os.path.dirname(_os.path.abspath(__file__)))
    _path = [p for p in _sys.path if _os.path.abspath(p or _os.curdir) != _parent]
    _spec = _machinery.BuiltinImporter.find_spec("math") or _machinery.PathFinder.find_spec("math", _path)
    _std = _util.module_from_spec(_spec)
    _spec.loader.exec_module(_std)
    _sys.modules["math"] = _std
    globals().update({k: v for k, v in vars(_std).items() if not k.startswith("__")})
else:
    from .theme import *  # noqa: F401,F403
    from .sampling import *  # noqa: F401,F403
    from .calculus import *  # noqa: F401,F403
    from .series import *  # noqa: F401,F403
    from .multivar import *  # noqa: F401,F403
    from .linalg import *  # noqa: F401,F403
    from .space3d import *  # noqa: F401,F403
    from .matrices import *  # noqa: F401,F403
    from .matops import *  # noqa: F401,F403
    from .factor import *  # noqa: F401,F403
    from .conformal import *  # noqa: F401,F403
    from .domain import *  # noqa: F401,F403
    from .live import *  # noqa: F401,F403
    from .sphere import *  # noqa: F401,F403
    from .contour import *  # noqa: F401,F403
    from .dynamics import *  # noqa: F401,F403
    from .phase import *  # noqa: F401,F403
    from .number import *  # noqa: F401,F403
    from .construct import *  # noqa: F401,F403
    from .proof import *  # noqa: F401,F403
    from .symmetry import *  # noqa: F401,F403
    from .curves import *  # noqa: F401,F403
    from .mesh import *  # noqa: F401,F403

    def __getattr__(name):
        if name in ("prob", "manifold", "gp"):  # the subpackages (gp: geometry processing), loaded when first used
            import importlib
            return importlib.import_module("." + name, __name__)
        raise AttributeError(f"module {__name__!r} has no attribute {name!r}")
