# Examples for splinx.math.matops. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% MatMul
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
W, H = 480, 200
AB = sm.MatMul([[1, 2], [3, 4]], [[5, 6], [7, -8]], 60, 80, size=16)   # row · column, entry by entry
sx.background(t.bg)
sx.add(AB)
for step in AB.steps():
    sx.play(step, duration=0.65)
sx.wait(0.3)
sx.Anim("math-matops-MatMul", W, H, fps=20).mp4(scale=1.3, bg=t.bg)

# %% Determinant
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
W, H = 480, 200
D = sm.Determinant([[2, 1, 3], [0, 4, 1], [5, 2, 0]], 30, 70, size=14, method="sarrus")   # Sarrus' diagonals
sx.background(t.bg)
sx.add(D)
steps = D.steps()
for step in steps:
    sx.play(step, duration=2.7 / len(steps))
sx.wait(0.3)
sx.Anim("math-matops-Determinant", W, H, fps=20).mp4(scale=1.3, bg=t.bg)
