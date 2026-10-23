"""Forms in the plane, in three short scenes: dx∧dy as oriented area (w turns once around v, the parallelograms
it passes stay behind in the colour of their sign, the signed area traced below), a grid bent by the fold map
F(x, y) = (x, y³ − (1 − x²)y) with every cell shaded by det DF and the fold det DF = 0 drawn in ink, and a square
shrinking around a point while ∮α / area settles on dα.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/manifold/forms.py
(writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

W, H = 480, 270
t = sm.math_theme()

# scene 1: oriented area
P1 = sx.Plot(20, 10, 250, 250, (-2.6, 2.6), (-2.6, 2.6))
fan = mf.SignedFan(P1, v=(2.0, 0.5), r=1.5, theta0=0.35, ghosts=18)
G = sx.Plot(300, 90, 160, 90, (0.35, 0.35 + 2 * np.pi), (-3.2, 3.2))
axis = lambda: sx.line(G.X(0.35), G.Y(0), G.X(0.35 + 2 * np.pi), G.Y(0), stroke=t.soft, width=0.6)  # noqa: E731

# scene 2: a fold
F = lambda x, y: (x, y ** 3 - (1 - x * x) * y)  # noqa: E731
P2 = sx.Plot(110, 10, 260, 250, (-1.6, 1.6), (-1.6, 1.6))
grid = mf.PullbackGrid(P2, F, n=12)

# scene 3: circulation per area
alpha = lambda x, y: (-y + 0.6 * np.sin(1.5 * y), x + 0.5 * np.sin(2 * x) * y)  # noqa: E731
P3 = sx.Plot(110, 10, 260, 250, (-1.6, 1.6), (-1.6, 1.6))
sq = mf.CirculationSquare(P3, alpha, (0.3, 0.2), h=1.6)
strokes = lambda: mf.covector_strokes(P3, alpha, n=12, k=3)  # noqa: E731
readout = lambda: sx.tex(rf"$\oint\alpha\,/\,h^2 = {sq.ratio():.3f}$", 380, 120, 10, t.ink)  # noqa: E731
limit = lambda: sx.tex(rf"$d\alpha = {sq.limit:.3f}$", 380, 140, 10, t.soft)  # noqa: E731

sx.background(t.bg)
graph = fan.graph(G)
sx.add(fan, axis, graph)
sx.play(fan.sweep(0.35 + 2 * np.pi), duration=4.0, ease="in_out")
sx.wait(0.5)
sx.remove(fan, axis, graph)
sx.add(grid)
sx.play(grid.to(1.0), duration=3.0, ease="in_out")
sx.wait(0.6)
sx.remove(grid)
sx.add(strokes, sq, readout, limit)
sx.play(sq.shrink(0.08), duration=3.0, ease="in_out")
sx.wait(0.6)
sx.Anim("forms", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline
