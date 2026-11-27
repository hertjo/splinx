"""Native flows: a phase portrait whose damping is keyed, comets running over it, and the Lorenz attractor beside
the distance between two of its trajectories. Every number is a Timeline track; the app redraws each frame.

Run: python examples/math/flows_live.py (writes figs/flows_live.splinx).
"""
import os

from splinx import draw as sx
import splinx.math as sm

with sx.doc("flows_live", 1280, 720):
    sx.background("#08072A")
    P = sx.Plot(20, 20, 600, 340, (-7.5, 7.5), (-4.25, 4.25))
    V = sm.vector_field(P, preset="pendulum", eigen=True, trajectories=[(-6.0, 2.9)])
    V.grow("Trajectory 1", at=0.5, duration=3)
    V.key("damping", 4, 0.25)
    V.key("damping", 6, 0.0)                     # the stable spirals open into centres
    sm.flow_particles(over=V, count=3000, trail=0.4, blend="add")
    A = sm.attractor("lorenz", pair=1e-9, start=(-8, 7, 27), origin=(960, 190), unit=4.0, rate=2.0)
    sm.separation_plot((700, 420, 520, 240), rate=2.0)
    sx.session().ex("anim.settings", duration=15, fps=30)
    sx.session().ex("file.save", path=os.path.abspath("figs/flows_live.splinx"))
