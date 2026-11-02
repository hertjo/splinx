"""Walk on spheres, as in a discrete differential geometry lecture: to solve Laplace's equation at x₀, draw the
largest ball about x₀ inside the region (its radius is the distance to the boundary: a signedDistance query),
jump to a random point on its sphere, and repeat until the walk is about at the boundary; the boundary value there,
averaged over many walks, is u(x₀). The whole walk is a Penrose trio: Penrose's geometric queries (signedDistance,
closestPoint) and circleRandom, its steps written with an indexed Substance.

Run from the app's Script panel to watch it on the timeline, or: python examples/diagram/penrose_walk_on_spheres.py (writes figs/*.mp4).
"""
import os

from splinx import draw as sx
import splinx.math as sm

W, H = 1000, 540
th = sm.math_theme()
_here = os.path.dirname(os.path.abspath(globals().get("__file__", ".")))
_pkg = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(sx.__file__))), "examples", "diagram")
HERE = next(os.path.join(d, "trios") for d in (_here, _pkg) if os.path.isdir(os.path.join(d, "trios")))
domain, substance, style = (open(os.path.join(HERE, "walk" + e)).read() for e in (".domain", ".substance", ".style"))
D = sx.penrose(domain, substance, style, x=330, y=40, seed=4)
STEPS = 12
shown = sx.Value(0.0)


def text():
    sx.text("walk on spheres", 40, 80, 24, th.ink)
    sx.tex(r"$\Delta u = 0$ in $\Omega$, $u = g$ on $\partial\Omega$", 40, 130, 18, th.soft)
    sx.tex(r"$u(x_0) = \mathbb{E}\,[\,g(x_k)\,]$", 40, 175, 22, th.sky)
    sx.text("each ball: as large as fits", 40, 240, 14, th.soft)
    sx.text("each jump: to a random point", 40, 262, 14, th.soft)
    sx.text("on its sphere", 40, 284, 14, th.soft)


def walk():
    k = shown()
    for s in D.shapes:
        if s.name.startswith("x_"):
            i = int(s.name.split(".")[0][2:])
            s.style["hidden"] = i > k
    D()


sx.background(th.bg)
sx.add(text, walk)
sx.wait(0.8)
for k in range(1, STEPS):
    sx.play(shown.to(float(k)), duration=0.55 if k < 4 else 0.35, ease="out_cubic", label=f"step {k}")
sx.wait(1.5)
sx.Anim("penrose_walk_on_spheres", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
