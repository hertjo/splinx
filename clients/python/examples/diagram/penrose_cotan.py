"""The cotan formula, as in a discrete differential geometry lecture, drawn from a Penrose trio: two triangles share
the edge ij; the angles α and β opposite it are marked, each triangle's circumcentre found, and the dual edge
joining them crosses ij at a right angle. Its length over |ij| is ½ (cot α + cot β): the cotan weight. Everything
is computed from the four vertices, which the optimiser places; the layout settles, then glides to another.

Run from the app's Script panel to watch it on the timeline, or: python examples/diagram/penrose_cotan.py (writes figs/*.mp4).
"""
import os

from splinx import draw as sx
import splinx.math as sm

W, H = 1060, 520
th = sm.math_theme()
_here = os.path.dirname(os.path.abspath(globals().get("__file__", ".")))
_pkg = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(sx.__file__))), "examples", "diagram")
HERE = next(os.path.join(d, "trios") for d in (_here, _pkg) if os.path.isdir(os.path.join(d, "trios")))
domain, substance, style = (open(os.path.join(HERE, "cotan" + e)).read() for e in (".domain", ".substance", ".style"))
D = sx.penrose(domain, substance, style, x=400, y=40, seed=2)
LAYOUTS = [D.solution, D.solve(seed=7)]
D.use(LAYOUTS[0])
settle, glide = sx.Value(0.0), sx.Value(0.0)


def text():
    sx.text("the cotan formula", 40, 80, 24, th.ink)
    sx.tex(r"$\frac{|e^*_{ij}|}{|e_{ij}|} = \tfrac12\,(\cot\alpha_{ij} + \cot\beta_{ij})$", 40, 130, 22, th.sky)
    sx.text("two triangles share the edge ij;", 40, 210, 14, th.soft)
    sx.text("the dashed dual edge joins their", 40, 232, 14, th.soft)
    sx.text("circumcentres, at right angles to ij", 40, 254, 14, th.soft)
    sx.text("cotan.domain · cotan.substance · cotan.style", 40, 470, 12, th.soft)


def diagram():
    if glide() > 0:
        k = glide()
        D.between(LAYOUTS[0], LAYOUTS[1], k * k * (3 - 2 * k))
    else:
        D.settle(settle())


sx.background(th.bg)
sx.add(text, diagram)
sx.play(settle.to(1.0), duration=3, ease="out_cubic", label="settle")
sx.wait(1.5)
sx.play(glide.to(1.0), duration=2.5, ease="linear", label="another mesh")
sx.wait(1.5)
sx.Anim("penrose_cotan", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
