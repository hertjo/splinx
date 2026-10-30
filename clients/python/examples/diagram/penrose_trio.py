"""A Penrose trio drawn by Splinx: the Domain (sets and their relations), the Substance (five sets, which contain which)
and the Style (how sets and relations look) are Penrose's own languages; sx.penrose compiles them, the optimiser
settles the diagram, and it glides to another valid layout (another seed).

Run from the app's Script panel to watch it on the timeline, or: python examples/diagram/penrose_trio.py (writes figs/*.mp4).
"""
import os

from splinx import draw as sx
import splinx.math as sm

W, H = 1000, 540
th = sm.math_theme()
# the trio's files: next to this example, or in the package's examples (the Script panel runs a copy elsewhere)
_here = os.path.dirname(os.path.abspath(globals().get("__file__", ".")))
_pkg = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(sx.__file__))), "examples", "diagram")
HERE = next(os.path.join(d, "trios") for d in (_here, _pkg) if os.path.isdir(os.path.join(d, "trios")))
domain, substance, style = (open(os.path.join(HERE, "sets" + e)).read() for e in (".domain", ".substance", ".style"))
D = sx.penrose(domain, substance, style, x=340, y=40, seed=2)
LAYOUTS = [D.solution, D.solve(seed=5)]
D.use(LAYOUTS[0])
settle, glide = sx.Value(0.0), sx.Value(0.0)


def program():
    sx.text("Substance", 40, 70, 13, th.soft)
    for i, line in enumerate(substance.strip().splitlines()):
        sx.text(line, 40, 100 + 24 * i, 15, th.sky if "(" in line else th.ink, font="Menlo")
    sx.text("sets.domain · sets.substance · sets.style", 40, 470, 12, th.soft)
    sx.text("sx.penrose(domain, substance, style)", 40, 494, 12, th.lilac)


def diagram():
    if glide() > 0:
        k = glide()
        D.between(LAYOUTS[0], LAYOUTS[1], k * k * (3 - 2 * k))
    else:
        D.settle(settle())


sx.background(th.bg)
sx.add(program, diagram)
sx.play(settle.to(1.0), duration=3, ease="out_cubic", label="settle")
sx.wait(1.5)
sx.play(glide.to(1.0), duration=2.5, ease="linear", label="another layout")
sx.wait(1.5)
sx.Anim("penrose_trio", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
