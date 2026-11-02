"""A tetrahedron, as in a discrete differential geometry lecture: its four vertices are points in space the
optimiser places (every edge nearly the same length), drawn through a camera (Penrose's lookAt, perspective and
project), faces and edges sorted by depth, one face picked out. The labels keep clear of each other in the image,
pushed out from the middle of the figure (a collect). Then the camera turns around it: ``D.params["turn"]``, read by
the Style as ``params.turn``, so the drawing follows without solving again.

Run from the app's Script panel to watch it on the timeline, or: python examples/diagram/penrose_tetrahedron.py (writes figs/*.mp4).
"""
import math
import os

from splinx import draw as sx
import splinx.math as sm

W, H = 1000, 540
th = sm.math_theme()
_here = os.path.dirname(os.path.abspath(globals().get("__file__", ".")))
_pkg = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(sx.__file__))), "examples", "diagram")
HERE = next(os.path.join(d, "trios") for d in (_here, _pkg) if os.path.isdir(os.path.join(d, "trios")))
domain, substance, style = (open(os.path.join(HERE, "tetrahedron" + e)).read()
                            for e in (".domain", ".substance", ".style"))
D = sx.penrose(domain, substance, style, x=400, y=30, seed=4)
settle, turn = sx.Value(0.0), sx.Value(0.0)


def text():
    sx.text("a 2-simplex in a 3-simplex", 40, 80, 24, th.ink)
    sx.tex(r"$\sigma = \{i, j, k\} \subset \{i, j, k, l\}$", 40, 128, 20, th.sky)
    sx.text("points in space, placed by the optimiser,", 40, 200, 14, th.soft)
    sx.text("seen through a camera; faces drawn far to near", 40, 222, 14, th.soft)
    sx.text("tetrahedron.domain · .substance · .style", 40, 500, 12, th.soft)


def figure():
    D.params["turn"] = turn()
    D.settle(settle())


sx.background(th.bg)
sx.add(text, figure)
sx.play(settle.to(1.0), duration=2.5, ease="out_cubic", label="settle")
sx.wait(0.5)
sx.play(turn.to(2 * math.pi), duration=7, ease="in_out_sine", label="turn the camera")
sx.wait(1)
sx.Anim("penrose_tetrahedron", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
