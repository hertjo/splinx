# Examples for splinx.math.manifold.degree. Each cell starts with "# %% <name>" and runs on its own.

# %% circle_degree
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
maps = [(lambda th: 2 * th + 0.5 * np.sin(3 * th), t.sky),
        (lambda th: th + 1.6 * np.sin(th), t.lilac),
        (lambda th: -th + 0.4 * np.sin(2 * th), t.violet)]
with sx.doc("manifold-circle-degree", 380, 230):
    sx.background(t.bg)
    P = sx.Plot(50, 15, 260, 180, (0, 2 * np.pi), (-2.4 * np.pi, 4.4 * np.pi))
    P.frame(xt=[(0, "0"), (np.pi, r"$\pi$"), (2 * np.pi, r"$2\pi$")],
            yt=[(k * 2 * np.pi, rf"${2 * k}\pi$" if k else "0") for k in (-1, 0, 1, 2)], col=t.soft)
    th = np.linspace(0, 2 * np.pi, 300)
    for k, (f, col) in enumerate(maps):
        P.line(th, f(th), col=col, w=1.6)
        sx.tex(rf"$\deg = {mf.circle_degree(f)}$", float(P.X(2 * np.pi)) + 4, float(P.Y(f(2 * np.pi))) + 3, 9, col)
    sx.text("lifts f(θ) of circle maps: degree = (f(2π) − f(0)) / 2π", 200, 222, 9, t.soft, anchor="center")

# %% preimages
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
f = lambda th: th + 1.6 * np.sin(th)  # noqa: E731
q = 3.1
pre = mf.preimages(f, q)
with sx.doc("manifold-preimages", 380, 230):
    sx.background(t.bg)
    P = sx.Plot(50, 15, 300, 180, (0, 2 * np.pi), (0, 2 * np.pi))
    P.frame(xt=[(0, "0"), (np.pi, r"$\pi$"), (2 * np.pi, r"$2\pi$")], yt=[(0, "0"), (q, "$q$"), (2 * np.pi, r"$2\pi$")],
            col=t.soft)
    th = np.linspace(0, 2 * np.pi, 600)
    y = np.mod(f(th), 2 * np.pi)
    jump = np.flatnonzero(np.abs(np.diff(y)) > np.pi) + 1
    for part in np.split(np.arange(len(th)), jump):
        P.line(th[part], y[part], col=t.ink, w=1.4)
    sx.line(P.X(0), P.Y(q), P.X(2 * np.pi), P.Y(q), stroke=t.soft, width=0.7, dash=[4, 3])
    for a, sign in pre:
        col = t.pos if sign > 0 else t.neg
        sx.line(P.X(a), P.Y(q), P.X(a), P.Y(0), stroke=col, width=0.7, dash=[2, 2])
        sx.dot(float(P.X(a)), float(P.Y(q)), 3.5, col)
    total = sum(s for _, s in pre)
    sx.text(f"{len(pre)} preimages of q, signs {[s for _, s in pre]}: sum {total} = degree", 200, 222, 9, t.soft,
            anchor="center")

# %% SignedPreimages
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
f = lambda th: th + 1.6 * np.sin(th)  # noqa: E731
sp = mf.SignedPreimages(200, 110, 48, f, q=1.8, horizontal=True, gap=210)
readout = lambda: sx.tex(rf"$\int f^*\omega = {sp.signed_integral():.3f},\ \int\omega = {sp.integral():.3f}$",  # noqa: E731
                         200, 215, 10, t.ink, "center")
sx.background(t.bg)
sx.add(sp, readout)
sx.play(sp.pull(1), duration=1.0, ease="in_out")
sx.play(sp.move(3.1), duration=1.8, ease="in_out")   # into the fold: three preimages, signs + − +
sx.Anim("manifold-signed-preimages", 400, 230, fps=20).mp4()
