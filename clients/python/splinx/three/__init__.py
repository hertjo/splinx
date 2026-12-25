"""The 3D pack, with live solids, shaded scenes with hidden lines, Gaussian splats and isosurfaces.

This pack gathers everything that draws in three dimensions. It offers two complementary routes: live solids that
stay editable in the document, and scenes computed here in Python with a depth buffer, which suit mathematical
surfaces and animations. Splats and isosurfaces supply the data that either route can show.

* Live solids (``extrude``, ``revolve``, ``inflate``, ``model``, ``solids``) are the app's own 3D effects, with
  ``checker`` and ``decal`` maps laid on their surfaces; ``render="wireframe"`` draws them as their edges, and
  ``expand_wireframes`` turns them into plain paths with exact hidden lines (clean vector line drawings).
* ``Scene3D`` draws shaded surfaces in a z-buffer, with vector lines cut where they are hidden, solids, 3D axes with
  ticks, 3D arrows and vector fields, a floor and axis labels; cameras and orbits animate it.
* Gaussian splats are drawn in 2D or projected from 3D.
* Isosurfaces are cut from fields sampled on grids (``Grid``, ``isosurface``, giving a ``Mesh``).

Everything here is also ``sx.<name>``; ``sx.help("three")`` lists it.
"""
from . import scene as _scene
from .scene import *  # noqa: F401,F403
from .gaussians import splats  # noqa: F401
from .iso import Grid, Mesh, isosurface  # noqa: F401
from .axes3d import ThreeDAxes  # noqa: F401
from .live import (Detail, Solid, checker, decal, detail, expand_wireframes, export_3d, extrude, inflate, intersect, material_presets, model, obj_text, plane,  # noqa: F401
                   revolve, solids, splat_scene, subtract, union)
from .video import render_video, turntable  # noqa: F401
from .gltf import ImportedScene, Member, import_scene  # noqa: F401

# Earlier versions had the scene in the module splinx.three: its private helpers stay here.
globals().update({k: v for k, v in vars(_scene).items() if k.startswith("_") and not k.startswith("__")})
