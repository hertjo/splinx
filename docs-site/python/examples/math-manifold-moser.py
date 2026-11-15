# Examples for splinx.math.manifold.moser. Each cell starts with "# %% <name>" and runs on its own.

# %% MoserFlow
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
f = lambda x, y: 1 + 0.9 * np.exp(-((x - .5) ** 2 + (y - .5) ** 2) / .03)  # noqa: E731
m = mf.MoserFlow(f, n=48, steps=40)
k = 6
masses = m.cell_masses(1.0, k=k, sub=12, quad=24)   # each image cell's f-mass: all 1/k²
with sx.doc("manifold-moser-flow", 380, 230):
    sx.background(t.bg)
    P = sx.Plot(15, 10, 200, 200, (0, 1), (0, 1))
    u = np.linspace(0, 1, 61)
    lines = [np.c_[np.full_like(u, a), u] for a in np.linspace(0, 1, k + 1)] + \
            [np.c_[u, np.full_like(u, a)] for a in np.linspace(0, 1, k + 1)]
    for L in lines:
        Q = m.positions(L, 1.0)
        P.line(Q[:, 0], Q[:, 1], col=t.sky, w=0.8, decimate=False)
    sx.rect(P.x0, P.y0, P.w, P.h, fill=None, stroke=t.ink, width=0.8)
    sx.text("ψ₁ of a 6 × 6 grid of equal squares", 115, 224, 9, t.soft, anchor="center")
    sx.text("f-mass of each image cell × 36:", 235, 40, 9, t.soft)
    for i in range(k):
        for j in range(k):
            sx.text(f"{masses[i, j] * k * k:.2f}", 245 + 22 * i, 180 - 22 * j, 7.5, t.ink)

# %% MoserView
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
f = lambda x, y: 1 + 0.7 * np.exp(-((x - .3) ** 2 + (y - .6) ** 2) / .02) + 0.5 * np.exp(-((x - .7) ** 2 + (y - .3) ** 2) / .03)  # noqa: E731
m = mf.MoserFlow(f, n=48, steps=40)
view = mf.MoserView(sx.Plot(20, 10, 220, 220, (0, 1), (0, 1)), m, k=10)
sx.background(t.bg)
sx.add(view)
sx.play(view.run(1.0), duration=2.5)
sx.wait(0.3)
sx.Anim("manifold-moser-view", 260, 240, fps=20).mp4()
