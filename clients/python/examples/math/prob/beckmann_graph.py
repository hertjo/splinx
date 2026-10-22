"""Beckmann's problem on a network: the cheapest flux J along the edges whose divergence is μ − ν. Mass sits at two
sources (sky, area ∝ mass) and must reach two sinks (violet). The optimal flux appears with edge widths ∝ |J| and
chevrons for its direction, packets of mass travel the routes, and the readout checks conservation
(div J = μ − ν at every node) and that its cost Σ w|J| is exactly W₁ for the shortest-path metric. Finally the
entropic plan routed the same way: still admissible, spread over more edges, dearer.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/prob/beckmann_graph.py
(writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

W, H = 480, 270
t = sm.math_theme()
P = sx.Plot(40, 50, 400, 200, (-0.5, 14.5), (-0.5, 7.0))

# a jittered lattice joined to nearest neighbours: shortest paths are unique, the flux forms river-like channels
grid = sp.grid_graph(15, 7).pos
G = sp.knn_graph(grid + sp.substream(4, "jitter").uniform(-0.3, 0.3, grid.shape), k=5)
src = sp.GMM([0.6, 0.4], [[1.5, 1.5], [2.5, 5.0]], [0.5, 0.35]).pdf(G.pos)
dst = sp.GMM([0.55, 0.45], [[12.5, 4.5], [11.5, 1.0]], [0.6, 0.3]).pdf(G.pos)
mu = np.where(src > 0.08 * src.max(), src, 0.0)
nu = np.where(dst > 0.08 * dst.max(), dst, 0.0)
mu, nu = mu / mu.sum(), nu / nu.sum()

exact = sp.beckmann(G, mu, nu)
spread = sp.beckmann(G, mu, nu, method="entropic", eps=1.5)
flow = sp.BeckmannFlow(P, exact, max_width=6.5)
flow.shown._now = 0.0
soft = sp.BeckmannFlow(P, spread, max_width=6.5)
packets = sp.MassPackets(P, exact, per_route=2, max_routes=40, r=2.6)

sx.background(t.bg)
sx.add(flow)
sx.wait(0.6)
sx.play(flow.grow(), duration=2.0)
sx.add(flow.readout(40, 24))
sx.add(packets)
sx.play(packets.run(2.0), duration=7.0, ease="linear")
sx.play(sx.FadeOut(packets), duration=0.4)
sx.play(sx.FadeOut(flow), sx.FadeIn(soft), duration=1.0)
sx.add(soft.readout(270, 24))
sx.wait(2.0)
sx.Anim("beckmann_graph", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline
