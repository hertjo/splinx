# Examples for splinx.math.prob.dbtm. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% HierarchicalCode
import numpy as np

from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
words = ["flow", "stream", "current", "map", "chart", "atlas", "model", "network", "graph"]
code = sp.HierarchicalCode((3, 3), words)          # word ↦ (cluster, word in cluster)
X = sp.ProductSimplex((3, 3), 240, 135, 100)
with sx.doc("math-prob-dbtm-HierarchicalCode", 480, 270):
    sx.background(t.bg)
    X()
    V, _ = X.pt(np.array([code.vertex(w) for w in words]))   # each word is a vertex of Δ² × Δ²
    c = V.mean(0)
    for w, v in zip(words, V):        # beside its vertex, away from the centre, on a backing where it meets an edge
        d = (v - c) / (np.linalg.norm(v - c) or 1)
        anchor = "left" if d[0] > 0.6 else "right" if d[0] < -0.6 else "center"
        anchor = {"current": "left", "model": "center", "network": "center"}.get(w, anchor)  # clear of the faces
        x = v[0] + {"left": 7, "right": -7, "center": 0}[anchor]
        y = v[1] + 2.5 if anchor != "center" else v[1] + 13 if d[1] > 0 else v[1] - 6
        sx.text(f"{w} {code.code(w)}", float(x), float(y), 6.5, t.soft, anchor=anchor, bg=t.bg)

# %% DBTMField
import numpy as np

from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
F = sp.DBTMField((3, 2), a=(5, 1), sigma=0.55, ts=80)        # the exact field on the prism Δ² × Δ¹
X = sp.ProductSimplex((3, 2), 240, 140, 95)
starts = np.c_[sp.Dirichlet([1, 1, 1]).sample(14, seed=1), sp.Dirichlet([1, 1]).sample(14, seed=2)]
with sx.doc("math-prob-dbtm-DBTMField", 480, 270):
    sx.background(t.bg)
    X()
    for x0 in starts:
        Q, _ = X.pt(F.streamline(x0, h=0.02, n=400))          # a streamline of b, stopped at a vertex
        sx.poly(Q, stroke=t.sky, width=0.8, fill=None, opacity=80)
    sp.particles(None, X.pt(starts)[0], r=1.6, color=t.lilac, clip=False)
    sx.text("streamlines of b from points inside the prism", 16, 24, 9, t.soft)

# %% CoarseToFine
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
F = sp.DBTMField((3, 3), a=(5, 1), sigma=0.55, ts=80)
X = sp.ProductSimplex((3, 3), 200, 140, 100)
view = sp.CoarseToFine(X, F, n=40, seed=1, ds=0.01)   # prior particles on the exact flow
sx.background(t.bg)
sx.add(X, view, view.readout(370, 120))               # soft → violet (cluster) → sky (word)
sx.play(view.run(0.8), duration=3.0, ease="linear")   # partway: some resolved, some not
sx.Anim("math-prob-dbtm-CoarseToFine", 480, 270, fps=15).mp4(scale=1.3)

# %% CommitmentPlot
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
F = sp.DBTMField((3, 3), a=(5, 1), sigma=0.55, ts=80)
P = sx.Plot(50, 25, 360, 180, (0, 1), (0, 1))
with sx.doc("math-prob-dbtm-CommitmentPlot", 480, 240):
    sx.background(t.bg)
    sp.CommitmentPlot(P, F, n_t=41, draws=300)()     # entropy per level, commitment times dotted
    sx.text("t", P.x0 + P.w + 6, P.y0 + P.h + 3, 9, t.soft)
    sx.text("H / log v", P.x0, P.y0 - 8, 9, t.soft)
    sx.text("cluster", P.x0 + 4, P.y0 + P.h + 18, 9, t.violet)
    sx.text("word", P.x0 + 60, P.y0 + P.h + 18, 9, t.sky)
