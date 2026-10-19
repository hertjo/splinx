"""A graph drawn vertex by vertex, then laid out as a circle, a tree and back to its springs.

Run from the app's Script panel to watch it on the timeline, or: python examples/cs/graph_layouts.py (writes figs/*.mp4).
"""
from splinx import draw as sx

V = list(range(1, 11))
E = [(1, 2), (1, 3), (1, 4), (2, 5), (2, 6), (3, 7), (4, 8), (4, 9), (8, 10), (6, 7), (9, 10)]
G = sx.Graph(V, E, 20, 15, 340, 180, layout="spring", r=9)
C = G.relayout("circular")
T = G.relayout("tree", root=1)

dots = [G.vertex(v) for v in V]
lines = [G.edge(a, b) for a, b in E]
sx.play(sx.Lagged(*[sx.Grow(d) for d in dots], lag=0.2), duration=1.5)
sx.play(sx.Lagged(*[sx.Create(e) for e in lines], lag=0.2), duration=1.2)
sx.remove(*lines, *dots)
sx.add(G)
sx.play(sx.Transform(G, C), duration=1.3)
sx.play(sx.Transform(C, T), duration=1.3)
sx.play(sx.Indicate(T.vertex(1)), duration=0.8)
sx.play(sx.Transform(T, G), duration=1.3)
sx.Anim("graph", 380, 210, fps=30).mp4()   # from the app's Script panel: also its timeline
