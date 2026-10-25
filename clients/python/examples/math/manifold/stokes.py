"""Stokes' theorem as cancellation. A region is cut into curvilinear cells, each tinted by dω and carrying its
own counter-clockwise loop; the loops widen to their cells' edges, where neighbours run in opposite directions, and
the inner edges fade until only the boundary is left. Then the planimeter: ½∮(x dy − y dx) swept out as signed
triangles adds up to the area.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/manifold/stokes.py
(writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

W, H = 480, 270
t = sm.math_theme()
P = sx.Plot(110, 5, 260, 260, (-1.5, 1.5), (-1.5, 1.5))


def blob(u, v):
    r = u * (1 + 0.17 * np.cos(3 * v + 0.4) + 0.09 * np.sin(2 * v))
    return r * np.cos(v), r * np.sin(v)


alpha = lambda x, y: (-y * np.cos(x), x + np.sin(2 * y) * x * x)  # noqa: E731
cells = mf.CellCirculation(P, blob, nu=5, nv=20, curl=lambda x, y: mf.curl2(alpha, x, y))
th = np.linspace(0, 2 * np.pi, 400)
pl = mf.Planimeter(P, np.stack(blob(np.ones_like(th), th), -1), origin=(0.2, -0.1))
readout = lambda: sx.tex(rf"$\tfrac12\oint x\,dy-y\,dx = {pl.area():.3f}$", 372, 130, 9, t.ink)  # noqa: E731

sx.background(t.bg)
sx.add(cells)
sx.wait(0.6)
sx.play(cells.grow(1), duration=2.0, ease="in_out")
sx.wait(0.3)
sx.play(cells.cancel(1), duration=2.0, ease="in_out")
sx.wait(0.6)
sx.remove(cells)
sx.add(pl, readout)
sx.play(pl.trace(1), duration=4.0)
sx.wait(0.8)
sx.Anim("stokes", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline
