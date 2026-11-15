# Examples for splinx.math.space3d. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% LinearSpace3D
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
W, H = 480, 270
S = sm.LinearSpace3D(0, 0, W, H, n=2, det=(16, 26), size=12)   # the lattice, the unit cube, î ĵ k̂ and det
sx.background(t.bg)
sx.add(S)
sx.wait(0.2)
sx.play(S.to([[1, 0.8, 0], [0, 1, 0.3], [0, 0, 0.8]]), S.turn(az=-30), duration=2.4)
sx.wait(0.3)
sx.Anim("math-space3d-LinearSpace3D", W, H, fps=20).mp4(scale=1.3, bg=t.bg)
