# Examples for splinx.diagram.solver. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% lbfgs
import numpy as np
from splinx import draw as sx
from splinx.diagram import ad
from splinx.diagram.solver import lbfgs


def f(z):                                       # the banana-shaped valley, with its exact gradient by ad
    x = ad.Var(z)
    e = (1 - x[0]) ** 2 + 100 * (x[1] - x[0] ** 2) ** 2
    e.backward()
    return float(e.value), x.grad


path = []
xmin, fmin = lbfgs(f, np.array([-1.5, 2.0]), history=path)
P = sx.Plot(40, 14, 300, 190, (-2, 2), (-1, 3))
gx, gy = np.meshgrid(np.linspace(-2, 2, 60), np.linspace(-1, 3, 60))
val = np.log10(1 + (1 - gx) ** 2 + 100 * (gy - gx ** 2) ** 2)
with sx.doc("diagram-solver-lbfgs", 360, 240):
    for x, y, v in zip(gx.ravel(), gy.ravel(), val.ravel()):        # the function, light where it is low
        g = int(255 - 26 * v)
        sx.rect(P.X(x) - 2.6, P.Y(y) - 1.7, 5.2, 3.4, fill=f"#{g:02x}{g:02x}ff", stroke=None)
    P.frame(xt="auto", yt="auto", grid=False)
    pts = P.P(*np.array([[-1.5, 2.0]] + path).T)
    sx.poly(pts, stroke="#E8590C", width=1.4)
    for p in pts:
        sx.circle(p[0], p[1], 2, fill="#E8590C")
    sx.circle(P.X(1), P.Y(1), 4, fill="#16143C")
    sx.text(f"{len(path)} steps to ({xmin[0]:.3f}, {xmin[1]:.3f})", 190, 234, 10, "#16143C", anchor="center")

# %% solve
import numpy as np
from splinx import draw as sx
from splinx.diagram import ad
from splinx.diagram.solver import solve

# Get close to a target outside the unit disc while staying inside it: the constraint |x| ≤ 1 becomes a penalty
# μ·max(0, |x| − 1)², and μ grows tenfold until it holds. The path ends on the disc's edge, nearest the target.
target = np.array([1.6, 1.1])


def energy(z, mu):
    x = ad.Var(z)
    e = ((x - target) ** 2).sum() + mu * ad.relu(ad.norm(x) - 1) ** 2
    e.backward()
    return float(e.value), x.grad


def violation(z):
    return max(float(np.linalg.norm(z)) - 1, 0.0)


path, state = [], {}
x, v = solve(energy, violation, np.array([-0.6, -0.5]), tol=1e-3, history=path, state=state)
P = sx.Plot(30, 10, 260, 200, (-1.4, 2.0), (-1.2, 1.4))
with sx.doc("diagram-solver-solve", 320, 250):
    t = np.linspace(0, 2 * np.pi, 120)
    sx.poly(P.P(np.cos(t), np.sin(t)), closed=True, fill="#EEF2FF", stroke="#3B5BDB", width=1.4)
    pts = P.P(*np.array(path).T)
    sx.poly(pts, stroke="#E8590C", width=1.3)
    for p in pts:
        sx.circle(p[0], p[1], 2, fill="#E8590C")
    sx.circle(P.X(x[0]), P.Y(x[1]), 5, fill="#3B5BDB", stroke="#16143C")
    sx.text("end", P.X(x[0]) - 10, P.Y(x[1]) + 4, 10, "#3B5BDB", anchor="right")
    sx.circle(P.X(target[0]), P.Y(target[1]), 5, fill="#16143C")
    sx.text("target", P.X(target[0]) + 8, P.Y(target[1]) + 4, 10, "#16143C")
    sx.text("|x| ≤ 1", P.X(-0.3), P.Y(0.1), 11, "#3B5BDB", anchor="center")
    sx.text(f"final μ = {state['mu']:.0e}, violation {v:.4f}", 160, 238, 10, "#16143C", anchor="center")
