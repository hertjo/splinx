# Examples for splinx.math.factor. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% Factorization
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
W, H = 480, 270
P = sx.Plot(0, 0, W, H, (-4.8, 4.8), (-2.7, 2.7))
L = sm.LinearMap(P, det=False, labels=False)
c, s = np.cos(np.pi / 6), np.sin(np.pi / 6)
# any product: a shear, then a 30° turn (the rightmost acts first)
F = sm.Factorization(L, [[c, -s], [s, c]] @ np.array([[1, 1], [0, 1]]),
                     [("R", [[c, -s], [s, c]]), ("S", [[1, 1], [0, 1]])], 14, 36, size=11)
sx.background(t.bg)
sx.add(L, F)
for step in F.steps():
    sx.play(step, duration=1.3)
sx.Anim("math-factor-Factorization", W, H, fps=20).mp4(scale=1.3, bg=t.bg)

# %% EigenDecomposition
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
W, H = 480, 270
P = sx.Plot(0, 0, W, H, (-4.8, 4.8), (-2.7, 2.7))
L = sm.LinearMap(P, det=False, labels=False, cell=False)
E = sm.EigenDecomposition(L, [[2, 1], [1, 2]], 14, 36, size=11)   # P⁻¹, then D, then P
sx.background(t.bg)
sx.add(L, E)
for step in E.steps():
    sx.play(step, duration=0.9)
sx.Anim("math-factor-EigenDecomposition", W, H, fps=20).mp4(scale=1.3, bg=t.bg)

# %% SVD
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
W, H = 480, 270
P = sx.Plot(0, 0, W, H, (-4.8, 4.8), (-2.7, 2.7))
L = sm.LinearMap(P, det=False, labels=False, cell=False)
S = sm.SVD(L, [[1, 2], [-0.5, 1.5]], 14, 36, size=11)   # Vᵀ, Σ, U: the unit circle becomes an ellipse
sx.background(t.bg)
sx.add(L, S)
for step in S.steps():
    sx.play(step, duration=0.9)
sx.Anim("math-factor-SVD", W, H, fps=20).mp4(scale=1.3, bg=t.bg)
