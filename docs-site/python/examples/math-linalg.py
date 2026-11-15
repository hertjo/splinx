# Examples for splinx.math.linalg. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% LinearPlane
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
with sx.doc("math-linalg-LinearPlane", 480, 270):
    sx.background(t.bg)
    P = sx.Plot(0, 0, 480, 270, (-4.8, 4.8), (-2.7, 2.7))
    sm.LinearPlane(P, [[1, 0.6], [0.2, 0.9]])()     # the grid seen through the matrix: no holes at the edges

# %% LinearMap
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
with sx.doc("math-linalg-LinearMap", 480, 270):
    sx.background(t.bg)
    P = sx.Plot(0, 0, 480, 270, (-4.8, 4.8), (-2.7, 2.7))
    # the bent grid over a faint copy of the original, î (sky), ĵ (violet), the unit cell and det
    # lint-ok: î, ĵ and det are drawn by LinearMap itself on the full-window grid it bends; the grid running under them is the design
    sm.LinearMap(P, [[2, 1], [0.5, 1.2]])()

# %% MatrixPath
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
th = np.radians(150)
R = [[np.cos(th), -np.sin(th)], [np.sin(th), np.cos(th)]]
with sx.doc("math-linalg-MatrixPath", 480, 296):
    sx.background(t.bg)
    for k, mode in enumerate(("linear", "auto")):
        path = sm.MatrixPath(R, mode=mode)          # called with t in [0, 1]
        P = sx.Plot(20 + 230 * k, 46, 210, 210, (-1.3, 1.3), (-1.3, 1.3))
        sq = np.array([[0, 0], [1, 0], [1, 1], [0, 1]], float)
        for s in np.linspace(0, 1, 9):
            M = path(s)
            q = sq @ np.asarray(M).T
            sx.poly([(P.X(x), P.Y(y)) for x, y in q], closed=True, fill=t.sky, opacity=10 + 60 * s, stroke=t.sky, width=0.6)
        sx.text(f'mode="{mode}"', P.x0 + 105, 284, 10, t.soft, anchor="center")
    sx.text("a 150° turn: the straight blend shrinks the square, auto turns it rigidly", 240, 18, 9, t.soft, anchor="center")

# %% eigen2
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
M = [[2, 1], [1, 2]]
e = sm.eigen2(M)                       # kind, values, unit eigenvectors
with sx.doc("math-linalg-eigen2-lines", 480, 270):
    sx.background(t.bg)
    P = sx.Plot(0, 0, 480, 270, (-4.8, 4.8), (-2.7, 2.7))
    sm.LinearPlane(P, M, opacity=45)()
    for lam, v in zip(e.values, e.vectors):
        a, b = -6 * np.asarray(v), 6 * np.asarray(v)
        sx.line(P.X(a[0]), P.Y(a[1]), P.X(b[0]), P.Y(b[1]), stroke=t.lilac, width=1.6)
        sx.text(f"λ = {lam:g}", P.X(2.2 * v[0]) + 6, P.Y(2.2 * v[1]) - 6, 11, t.lilac, bg=t.bg)
    sx.text(f"kind: {e.kind}", 14, 24, 11, t.ink, bg=t.bg)

# %% Eigen2
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
cases = {"distinct": [[2, 1], [1, 2]], "defective": [[1, 1], [0, 1]], "complex": [[0.8, -0.9], [0.9, 0.8]]}
with sx.doc("math-linalg-Eigen2-kinds", 480, 270):
    sx.background(t.bg)
    for k, (name, M) in enumerate(cases.items()):
        e = sm.eigen2(M)                     # an Eigen2: what eigen2 found
        assert isinstance(e, sm.Eigen2)
        P = sx.Plot(10 + 157 * k, 30, 145, 145, (-2.2, 2.2), (-2.2, 2.2))
        sm.LinearPlane(P, M, opacity=50)()
        for v in e.vectors:
            sx.line(P.X(-2.1 * v[0]), P.Y(-2.1 * v[1]), P.X(2.1 * v[0]), P.Y(2.1 * v[1]), stroke=t.lilac, width=1.6)
        vals = ", ".join(f"{complex(l):.2f}".strip("()").replace("j", "i").replace("+0.00i", "") for l in e.values)
        sx.text(e.kind, P.x0 + 72, 200, 11, t.ink, anchor="center")
        sx.text(vals, P.x0 + 72, 218, 9, t.soft, anchor="center")
        if e.kind == "complex":
            sx.text(f"r = {e.r:.2f}, θ = {np.degrees(e.theta):.0f}°", P.x0 + 72, 234, 9, t.soft, anchor="center")

# %% EigenProbe
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
with sx.doc("math-linalg-EigenProbe", 480, 270):
    sx.background(t.bg)
    P = sx.Plot(0, 0, 480, 270, (-4.8, 4.8), (-2.7, 2.7))
    L = sm.LinearMap(P, [[2, 1], [1, 2]], basis=False, cell=False, det=False)
    L()
    sm.EigenProbe(L, n=32, r=1.2)()          # images M v that stay on their line glow: the eigenvectors

# %% MatVec
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
W, H = 480, 270
P = sx.Plot(0, 0, W, H, (-4.0, 12.9), (-1.2, 8.3))
L = sm.LinearMap(P, [[1, 2], [3, 1]], cell=False, det=False, labels=False)
mv = sm.MatVec(L, (2, 1), eq=(14, 34), size=11)    # A v = v₁ a₁ + v₂ a₂, tip to tail
sx.background(t.bg)
sx.add(L, mv)
for step in mv.steps():
    sx.play(step, duration=0.65)
sx.wait(0.3)
sx.Anim("math-linalg-MatVec", W, H, fps=20).mp4(scale=1.3, bg=t.bg)

# %% ChangeOfBasis
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
W, H = 480, 270
P = sx.Plot(0, 0, W, H, (-4.8, 4.8), (-2.7, 2.7))
L = sm.LinearMap(P, det=False, labels=False)
cb = sm.ChangeOfBasis(L, [[1, 1], [0, 1]], [[1, -1], [1, 1]], eq=(14, 34), size=12)   # B⁻¹ A B
sx.background(t.bg)
sx.add(L, cb)
sx.play(cb.show(), duration=0.5)
for step in cb.steps():
    sx.play(step, duration=0.8)
sx.Anim("math-linalg-ChangeOfBasis", W, H, fps=20).mp4(scale=1.3, bg=t.bg)
