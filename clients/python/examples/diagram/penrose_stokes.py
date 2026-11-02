"""Integrating over a region, as in a discrete differential geometry lecture: Ω cut into little squares by a grid
(clipped to the region: a Penrose Group with a clipPath), one square picked out, and the outward normals along
its boundary ∂Ω. Stokes' theorem: the circulations of the squares cancel inside and add up along the boundary.

Run from the app's Script panel to watch it on the timeline, or: python examples/diagram/penrose_stokes.py (writes figs/*.mp4).
"""
import os

from splinx import draw as sx
import splinx.math as sm

W, H = 1000, 540
th = sm.math_theme()
_here = os.path.dirname(os.path.abspath(globals().get("__file__", ".")))
_pkg = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(sx.__file__))), "examples", "diagram")
HERE = next(os.path.join(d, "trios") for d in (_here, _pkg) if os.path.isdir(os.path.join(d, "trios")))
domain, substance, style = (open(os.path.join(HERE, "stokes" + e)).read() for e in (".domain", ".substance", ".style"))
D = sx.penrose(domain, substance, style, x=330, y=40, seed=1)
shown = sx.Value(0.0)


def text():
    sx.text("integration over a region", 40, 80, 24, th.ink)
    sx.tex(r"$\int_\Omega d\omega = \int_{\partial\Omega} \omega$", 40, 140, 26, th.sky)
    sx.text("cut Ω into little squares: inside,", 40, 210, 14, th.soft)
    sx.text("neighbours' edges cancel; what is left", 40, 232, 14, th.soft)
    sx.text("is the boundary, with its normals", 40, 254, 14, th.soft)
    sx.tex(r"$\Omega$", 520, 300, 26, th.ink)
    sx.tex(r"$\partial\Omega$", 960, 210, 22, "#9A93F5")


def figure():
    k = shown()
    for s in D.shapes:
        if s.name.startswith("n_"):
            s.style["hidden"] = int(s.name.split(".")[0][2:]) >= k
    D()


sx.background(th.bg)
sx.add(figure, text)
sx.wait(1.0)
sx.play(shown.to(14.0), duration=3, ease="linear", label="outward normals")
sx.wait(1.5)
sx.Anim("penrose_stokes", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
