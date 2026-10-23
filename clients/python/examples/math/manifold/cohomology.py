"""Two pictures from cohomology. The zig-zag: in a short exact sequence of complexes a class c is lifted to b,
differentiated to db, which comes from a unique a in the first complex: δc = [a]. Then integration along the
fibre: a blob on M × R squeezed onto M and spread back along a fixed bump.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/manifold/cohomology.py
(writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

W, H = 480, 270
t = sm.math_theme()
nodes = {"Ak": (90, 70, r"$A^k$"), "Bk": (240, 70, r"$B^k$"), "Ck": (390, 70, r"$C^k$"),
         "Ak1": (90, 190, r"$A^{k+1}$"), "Bk1": (240, 190, r"$B^{k+1}$"), "Ck1": (390, 190, r"$C^{k+1}$")}
arrows = [("Ak", "Bk", r"$i$"), ("Bk", "Ck", r"$j$"), ("Ak1", "Bk1", r"$i$"), ("Bk1", "Ck1", r"$j$"),
          ("Ak", "Ak1", r"$d$"), ("Bk", "Bk1", r"$d$"), ("Ck", "Ck1", r"$d$")]
D = mf.Diagram(nodes, arrows, size=14)
tok = mf.DiagramToken(D, ["Ck", "Bk", "Bk1", "Ak1"], labels=[r"$c$", r"$b$", r"$db$", r"$a$"])
fib = mf.FibreIntegral(sx.Plot(140, 15, 200, 190, (-1.5, 1.5), (-2, 2)),
                       lambda x, s: np.exp(-((x - 0.3) ** 2 / 0.1 + (s - 0.6) ** 2 / 0.2)) * (1 + 0.6 * np.sin(3 * x)))

sx.background(t.bg)
sx.add(D, tok)
sx.play(D.light("Ck"), duration=0.6)
for k, key in ((1, "Bk"), (2, "Bk1"), (3, "Ak1")):
    sx.play(tok.go(k), D.light(key), duration=1.2, ease="in_out")
sx.wait(0.6)
sx.remove(D, tok)
sx.add(fib)
sx.play(fib.to(1), duration=2.5, ease="in_out")
sx.play(fib.to(2), duration=2.5, ease="in_out")
sx.wait(0.5)
sx.Anim("cohomology", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline
