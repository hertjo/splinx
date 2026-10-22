"""A crescent flows into a ring along its optimal transport plan: first the coupling lines of the exact plan
(squared distances; for two uniform clouds of 300 points it is a permutation), then McCann's displacement
interpolation — every point moves on its straight line at constant speed, the colour mixing from sky to violet.
Optimal lines never cross, so neither do the moving points.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/prob/mccann.py
(writes figs/*.mp4).
"""
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

W, H = 480, 270
t = sm.math_theme()
P = sx.Plot(0, 0, W, H, (-4.6, 4.6), (-2.6, 2.6))

crescent = sp.Cloud.crescent(300, 1.25, center=(-2.1, 0.0), seed=4)
ring = sp.Cloud.ring(300, 1.1, 0.05, center=(2.1, 0.0), seed=5)
plan = sp.ot_exact(crescent, ring)

lines = sp.CouplingLines(P, plan, progress=0.0)
mc = sp.McCann(P, plan, r=1.5)
ghost = lambda: (sp.particles(P, crescent.x, r=1.2, color=t.sky, opacity=35),   # noqa: E731
                 sp.particles(P, ring.x, r=1.2, color=t.violet, opacity=35))

sx.background(t.bg)
sx.add(ghost, lines, mc)
sx.wait(0.4)
sx.play(lines.grow(), duration=2.0)
sx.wait(0.5)
sx.play(lines.fade(0.3), duration=0.6)
sx.play(mc.to(1.0), duration=4.0, ease="in_out")
sx.wait(0.5)
sx.play(mc.to(0.0), duration=2.5, ease="in_out")
sx.wait(0.4)
sx.Anim("mccann", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline
