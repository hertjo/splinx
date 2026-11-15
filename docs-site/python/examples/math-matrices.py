# Examples for splinx.math.matrices. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% Matrix
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
W, H = 480, 200
A = sm.Matrix([[2, 1, 5], [4, 3, 11]], 40, 100, size=18, aug=2)   # an augmented matrix [A | b]
sx.background(t.bg)
sx.add(A)
steps = A.rref()                        # Gauss–Jordan as row operations, exact with fractions
for step in steps:
    sx.play(step, duration=2.6 / len(steps))
sx.wait(0.3)
sx.Anim("math-matrices-Matrix", W, H, fps=20).mp4(scale=1.3, bg=t.bg)
