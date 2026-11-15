# Examples for splinx.math.manifold.flows. Each cell starts with "# %% <name>" and runs on its own.

# %% flow_map
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
field = lambda x, y: (-y + 0.2 * x, x + 0.2 * y)  # noqa: E731   a spiral source
g = np.linspace(-0.5, 0.5, 11)
X0 = np.stack(np.meshgrid(g, g), -1).reshape(-1, 2) + (0.7, 0.0)
X1 = mf.flow_map(field, X0, t=1.2)
with sx.doc("manifold-flow-map", 300, 260):
    sx.background(t.bg)
    P = sx.Plot(20, 10, 260, 230, (-0.6, 2.2), (-0.7, 1.78))
    for pts, col in ((X0, t.soft), (X1, t.sky)):
        sx.multi([P.P(*pts.reshape(11, 11, 2)[i].T) for i in range(11)] +
                 [P.P(*pts.reshape(11, 11, 2)[:, j].T) for j in range(11)], stroke=col, width=0.7, fill=None)
    sx.text("a square of points and its image under the flow for t = 1.2", 150, 252, 9, t.soft, anchor="center")

# %% flow_paths2
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
field = lambda x, y: (y, -np.sin(x) - 0.15 * y)  # noqa: E731   a damped pendulum
g = np.linspace(-2.6, 2.6, 7)
X0 = np.stack(np.meshgrid(g, g * 0.8), -1).reshape(-1, 2)
paths = mf.flow_paths2(field, X0, T=8.0, steps=240)            # (steps + 1, n, 2)
with sx.doc("manifold-flow-paths2", 340, 230):
    sx.background(t.bg)
    P = sx.Plot(20, 10, 300, 200, (-3.3, 3.3), (-2.4, 2.4))
    for i in range(paths.shape[1]):
        P.line(paths[:, i, 0], paths[:, i, 1], col=t.sky, w=0.8, decimate=False)
        sx.dot(float(P.X(paths[0, i, 0])), float(P.Y(paths[0, i, 1])), 1.8, t.ink)
    sx.text("trajectories of a damped pendulum, rk4", 170, 224, 9, t.soft, anchor="center")

# %% divergence2
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
field = lambda x, y: (np.sin(x) * np.cos(0.5 * y), 0.6 * y * np.cos(x))  # noqa: E731
with sx.doc("manifold-divergence2", 320, 240):
    sx.background(t.bg)
    P = sx.Plot(20, 10, 280, 200, (-3, 3), (-2.1, 2.1))
    n = 120
    xs, ys = np.linspace(-3, 3, n), np.linspace(2.1, -2.1, n)
    X, Y = np.meshgrid(xs, ys)
    D = mf.divergence2(field, X, Y)
    a = np.clip(D / np.abs(D).max(), -1, 1)[..., None]
    pos, neg, bg = np.array([30, 170, 243.]), np.array([107, 103, 238.]), np.array([8, 7, 42.])
    img = np.zeros((n, n, 4), np.uint8)
    img[..., :3] = np.where(a > 0, bg + (pos - bg) * a, bg + (neg - bg) * -a)
    img[..., 3] = 255
    sx.image(img, P.x0, P.y0, P.w, P.h, name="div", smooth=True)
    for x in np.linspace(-2.7, 2.7, 13):
        for y in np.linspace(-1.8, 1.8, 9):
            u, v = field(x, y)
            sx.arrow((float(P.X(x)), float(P.Y(y))), (float(P.X(x + 0.25 * u)), float(P.Y(y + 0.25 * v))), t.ink, 0.6, 3)
    sx.text("div X: sky where the flow spreads out, violet where it gathers", 160, 230, 9, t.soft, anchor="center")

# %% FormTransport
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
P = sx.Plot(40, 5, 240, 230, (-2.1, 2.1), (-2.0, 2.0))
field = lambda x, y: (-y + 0.25 * x, x + 0.25 * y)  # noqa: E731
drag = mf.FormTransport(P, field, lambda x, y: np.cos(x) * np.cos(y), n=11, T=1.6, window=(-1.2, 1.2, -1.2, 1.2))
grow = lambda: sx.text(f"tile area x {np.median(drag.areas() / drag.area0):.2f}", 160, 232, 9, t.soft,  # noqa: E731
                       anchor="center")
sx.background(t.bg)
sx.add(drag, grow)
sx.play(drag.run(), duration=2.5)
sx.Anim("manifold-form-transport", 320, 240, fps=20).mp4()
