# Examples for splinx.math.multivar. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% level_sets
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
f = lambda x, y: 0.25 * (x**2 - 2.2) ** 2 + 0.9 * y**2 + 0.25 * x     # a double well
with sx.doc("math-multivar-level_sets", 480, 270):
    sx.background(t.bg)
    P = sx.Plot(0, 0, 480, 270, (-3.2, 3.2), (-1.8, 1.8))
    sm.level_sets(P, f, levels=14, width=1.1)       # violet (low) → sky (high)

# %% level_colors
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
cols = sm.level_colors(range(9), low=t.deep, high=t.lilac)      # one colour per level, low → high
with sx.doc("math-multivar-level_colors", 480, 270):
    sx.background(t.bg)
    P = sx.Plot(0, 0, 480, 270, (-3.2, 3.2), (-1.8, 1.8))
    f = lambda x, y: x**2 + 2 * y**2 + 0.3 * x * y
    sm.level_sets(P, f, levels=[0.1 + 0.6 * k for k in range(9)], colors=cols, width=1.4)
    for k, c in enumerate(cols):
        sx.rect(20 + 16 * k, 236, 14, 14, fill=c)

# %% gradient
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
f = lambda x, y: np.sin(x) * np.cos(y)
with sx.doc("math-multivar-gradient", 480, 270):
    sx.background(t.bg)
    P = sx.Plot(0, 0, 480, 270, (-3.2, 3.2), (-1.8, 1.8))
    sm.level_sets(P, f, levels=12, width=0.8)
    X, Y = np.meshgrid(np.linspace(-2.8, 2.8, 15), np.linspace(-1.5, 1.5, 8))
    fx, fy = sm.gradient(f, X, Y)            # ∇f at the grid points (complex step when f allows it)
    P.quiver(X, Y, fx, fy, col=t.ink, w=0.8)

# %% gradient_field
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
f = lambda x, y: 0.25 * (x**2 - 2.2) ** 2 + 0.9 * y**2 + 0.25 * x
with sx.doc("math-multivar-gradient_field", 480, 270):
    sx.background(t.bg)
    P = sx.Plot(0, 0, 480, 270, (-3.2, 3.2), (-1.8, 1.8))
    sm.level_sets(P, f, levels=12, width=0.8, opacity=60)
    sm.gradient_field(P, f, n=20)            # arrows of ∇f, length ∝ √|∇f|

# %% flow_paths
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
f = lambda x, y: 0.25 * (x**2 - 2.2) ** 2 + 0.9 * y**2 + 0.25 * x
grad = lambda x, y: sm.gradient(f, x, y)
field = lambda x, y: tuple(-g for g in grad(x, y))                   # steepest descent
starts = np.random.default_rng(1).uniform([-3, -1.7], [3, 1.7], (30, 2))
paths = sm.flow_paths(field, starts, dt=0.03, steps=200)              # (201, 30, 2)
with sx.doc("math-multivar-flow_paths", 480, 270):
    sx.background(t.bg)
    P = sx.Plot(0, 0, 480, 270, (-3.2, 3.2), (-1.8, 1.8))
    sm.level_sets(P, f, levels=12, width=0.7, opacity=50)
    for i in range(paths.shape[1]):
        P.line(paths[:, i, 0], paths[:, i, 1], col=t.sky, w=1.0)
    P.dots(starts[:, 0], starts[:, 1], r=1.6, col=t.lilac)
    P.dots(paths[-1, :, 0], paths[-1, :, 1], r=2.4, col=t.ink)

# %% GradientFlow
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
W, H = 480, 270
P = sx.Plot(0, 0, W, H, (-3.2, 3.2), (-1.8, 1.8))
f = lambda x, y: 0.25 * (x**2 - 2.2) ** 2 + 0.9 * y**2 + 0.25 * x
fl = sm.GradientFlow(P, f, starts=np.random.default_rng(2).uniform([-3, -1.7], [3, 1.7], (40, 2)),
                     duration=4.0, trail=1.2)   # particles running downhill with fading trails
sx.background(t.bg)
sx.add(lambda: sm.level_sets(P, f, levels=12, width=0.8, opacity=60), fl)
sx.play(fl.run(4.0), duration=2.8)
sx.Anim("math-multivar-GradientFlow", W, H, fps=20).mp4(scale=1.3, bg=t.bg)

# %% planar
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
g = lambda X: np.exp(-0.5 * np.sum((X - [0.8, 0.2]) ** 2, axis=-1)) + np.exp(-np.sum((X + [1.2, 0.3]) ** 2, axis=-1))
f = sm.planar(g)                       # a function of points (…, 2) as a function of (x, y)
with sx.doc("math-multivar-planar", 480, 270):
    sx.background(t.bg)
    P = sx.Plot(0, 0, 480, 270, (-3.2, 3.2), (-1.8, 1.8))
    sm.level_sets(P, f, levels=10, width=1.0)
    sm.gradient_field(P, f, n=18, opacity=70)

# %% surface_with_levels
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
f = lambda x, y: np.exp(-((x - 0.8) ** 2 + y**2)) + 0.7 * np.exp(-((x + 1.1) ** 2 + 2 * (y - 0.5) ** 2))
with sx.doc("math-multivar-surface_with_levels", 480, 270):
    sx.background(t.bg)
    S = sx.Scene3D(480, 270, az=-58, el=30, box=((-3, 3), (-2.5, 2.5), (-0.4, 1.1)), aspect=(1, 0.85, 0.5))
    sm.surface_with_levels(S, f, levels=8, n=56)     # coloured by height, levels lifted and on the floor
