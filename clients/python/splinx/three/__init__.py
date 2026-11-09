"""Pack ``splinx.three``: 3D figures. Live solids (``extrude``, ``revolve``, ``inflate``, ``model``, ``solids``: the
app's own 3D effects, with ``checker`` and ``decal`` maps); ``Scene3D`` (shaded surfaces in a z-buffer with vector
lines cut where hidden, solids, 3D axes with ticks, 3D arrows and vector fields, a floor and axis labels), cameras and
orbits; Gaussian splats (2D and projected from 3D); and isosurfaces of fields sampled on grids (``Grid``,
``isosurface`` → ``Mesh``).

Everything here is also ``sx.<name>``; ``sx.help("three")`` lists it.
"""
from . import scene as _scene
from .scene import *  # noqa: F401,F403
from .gaussians import splats  # noqa: F401
from .iso import Grid, Mesh, isosurface  # noqa: F401
from .axes3d import ThreeDAxes  # noqa: F401
from .live import (Solid, checker, decal, export_3d, extrude, inflate, intersect, material_presets, model, obj_text, plane,  # noqa: F401
                   revolve, solids, splat_scene, subtract, union)
from .video import render_video, turntable  # noqa: F401

# Earlier versions had the scene in the module splinx.three: its private helpers stay here.
globals().update({k: v for k, v in vars(_scene).items() if k.startswith("_") and not k.startswith("__")})
