"""Coarse-to-fine Beckmann transport on Δ² × Δ², the model of J. Herter's "Discrete Beckmann Transport on Products
of Simplices". Nine words in three clusters are coded as (cluster, word): the vertices of the 3-3 duoprism, drawn
through the paper's linear map. Sixty prior particles follow the exact autonomous field (Prop. 3.3) with the
cluster on schedule (1 − t)⁵ and the word on (1 − t)¹, σ = 0.55: each first enters the word triangle of a cluster
(violet), and only then resolves a word (sky). Right: the posterior entropy of each level along the interpolant,
with the commitment times t*₁ < t*₂ of Thm. 4.5 dotted.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/prob/coarse_to_fine.py
(writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

W, H = 480, 270
t = sm.math_theme()
words = ["flow", "stream", "current", "map", "chart", "atlas", "model", "network", "graph"]
code = sp.HierarchicalCode((3, 3), words)
F = sp.DBTMField((3, 3), a=(5, 1), sigma=0.55)
X = sp.ProductSimplex((3, 3), 175, 146, 98)
view = sp.CoarseToFine(X, F, n=60, seed=1)
P = sx.Plot(338, 52, 120, 86, (0, 1), (0, 1))
commit = sp.CommitmentPlot(P, F)


def labels():
    V, _ = X.pt(np.array([code.vertex(w) for w in words]))
    c = V.mean(0)
    for w, v in zip(words, V):
        d = (v - c) / (np.linalg.norm(v - c) or 1)
        sx.text(w, float(v[0] + 9 * d[0]), float(v[1] + 9 * d[1] + 3), 6.5, t.soft, anchor="center")


def axes():
    sx.text("t", P.x0 + P.w + 6, P.y0 + P.h + 3, 7, t.soft)
    sx.text("H / log v", P.x0, P.y0 - 6, 7, t.soft)
    sx.text("cluster", P.x0 + 4, P.y0 + P.h + 13, 7, t.violet)
    sx.text("word", P.x0 + 50, P.y0 + P.h + 13, 7, t.sky)


sx.background(t.bg)
sx.add(X, labels, view, commit, axes, view.readout(338, 196))
sx.wait(0.6)
sx.play(view.run(1.3), X.turn(30), duration=8.0, ease="linear")
sx.wait(1.0)
sx.Anim("coarse_to_fine", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline
