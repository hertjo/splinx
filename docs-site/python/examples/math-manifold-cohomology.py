# Examples for splinx.math.manifold.cohomology. Each cell starts with "# %% <name>" and runs on its own.

# %% Diagram
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
nodes = {"Ak": (70, 50, r"$A^k$"), "Bk": (180, 50, r"$B^k$"), "Ck": (290, 50, r"$C^k$"),
         "Ak1": (70, 150, r"$A^{k+1}$"), "Bk1": (180, 150, r"$B^{k+1}$"), "Ck1": (290, 150, r"$C^{k+1}$")}
arrows = [("Ak", "Bk", r"$i$"), ("Bk", "Ck", r"$j$"), ("Ak1", "Bk1", r"$i$"), ("Bk1", "Ck1", r"$j$"),
          ("Ak", "Ak1", r"$d$"), ("Bk", "Bk1", r"$d$"), ("Ck", "Ck1", r"$d$")]
D = mf.Diagram(nodes, arrows, size=14, gap=24)   # gap: room round each node, wide enough for A^{k+1}
with sx.doc("manifold-diagram", 360, 200):
    sx.background(t.bg)
    D()   # a drawing function: call it on a page, or sx.add(D) in an animation
    sx.text("a commutative diagram of cochain complexes", 180, 190, 9, t.soft, anchor="center")

# %% DiagramToken
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
nodes = {"Ak": (70, 50, r"$A^k$"), "Bk": (180, 50, r"$B^k$"), "Ck": (290, 50, r"$C^k$"),
         "Ak1": (70, 150, r"$A^{k+1}$"), "Bk1": (180, 150, r"$B^{k+1}$"), "Ck1": (290, 150, r"$C^{k+1}$")}
arrows = [("Ak", "Bk", r"$i$"), ("Bk", "Ck", r"$j$"), ("Ak1", "Bk1", r"$i$"), ("Bk1", "Ck1", r"$j$"),
          ("Ak", "Ak1", r"$d$"), ("Bk", "Bk1", r"$d$"), ("Ck", "Ck1", r"$d$")]
D = mf.Diagram(nodes, arrows, size=14)
tok = mf.DiagramToken(D, ["Ck", "Bk", "Bk1", "Ak1"], labels=[r"$c$", r"$b$", r"$db$", r"$a$"])
sx.background(t.bg)
sx.add(D, tok)
sx.play(D.light("Ck"), duration=0.3)
for k, key in ((1, "Bk"), (2, "Bk1"), (3, "Ak1")):
    sx.play(tok.go(k), D.light(key), duration=0.8, ease="in_out")
sx.wait(0.3)
sx.Anim("manifold-diagram-token", 360, 200, fps=20).mp4()

# %% FibreIntegral
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
w = lambda x, s: np.exp(-((x - 0.3) ** 2 / 0.1 + (s - 0.6) ** 2 / 0.2)) * (1 + 0.6 * np.sin(3 * x))  # noqa: E731
fib = mf.FibreIntegral(sx.Plot(60, 10, 200, 160, (-1.5, 1.5), (-2, 2)), w, profile_height=24)
sx.background(t.bg)
sx.add(fib)
sx.play(fib.to(1), duration=1.3, ease="in_out")
sx.play(fib.to(2), duration=1.3, ease="in_out")
sx.wait(0.3)
sx.Anim("manifold-fibre-integral", 320, 220, fps=20).mp4()
