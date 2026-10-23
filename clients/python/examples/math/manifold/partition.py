"""A partition of unity on the circle and its building block: the flat function e^(−1/t), its mirror, the smooth
step they make, then four arcs covering the circle, their bumps rising and normalising into ρ_1 … ρ_4, which
stack into a ring of constant thickness: Σ ρ_i = 1.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/manifold/partition.py
(writes figs/*.mp4).
"""
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

W, H = 480, 270
t = sm.math_theme()
P = sx.Plot(40, 40, 170, 190, (-0.4, 1.4), (-0.1, 1.15))
axes = lambda: (sx.line(P.X(-0.4), P.Y(0), P.X(1.4), P.Y(0), stroke=t.soft, width=0.6),  # noqa: E731
                sx.line(P.X(0), P.Y(-0.1), P.X(0), P.Y(1.15), stroke=t.soft, width=0.6))
build = mf.BumpBuild(P)
pu = mf.PartitionOfUnity.circle(4, offset=0.4)
ring = mf.StackedBumps(350, 135, 62, pu, [t.sky, t.violet, t.lilac, t.deep], h=26)

sx.background(t.bg)
sx.add(axes, build, ring)
sx.play(build.to(1), duration=1.6)
sx.play(build.to(2), duration=1.0)
sx.play(build.to(3), duration=1.6, ease="in_out")
sx.play(ring.rise(1), duration=1.6, ease="in_out")
sx.wait(0.3)
sx.play(ring.normalise(1), duration=2.0, ease="in_out")
sx.wait(0.8)
sx.Anim("partition", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline
