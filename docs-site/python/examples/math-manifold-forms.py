# Examples for splinx.math.manifold.forms. Each cell starts with "# %% <name>" and runs on its own.

# %% signed_area
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
v = np.array([2.0, 0.5])
with sx.doc("manifold-signed-area", 400, 200):
    sx.background(t.bg)
    for k, w in enumerate([(0.6, 1.4), (1.2, -1.0)]):
        P = sx.Plot(15 + 195 * k, 10, 180, 160, (-0.4, 3.6), (-1.4, 2.2))
        a = mf.signed_area(v, w)
        col = t.pos if a > 0 else t.neg
        quad = P.P(*np.array([[0, 0], v, v + w, w]).T)
        sx.poly(quad, True, fill=col, stroke=col, width=0.8, opacity=30)
        sx.arrow(tuple(P.P(0, 0)[0]), tuple(P.P(*v)[0]), t.ink, 1.2, 6)
        sx.arrow(tuple(P.P(0, 0)[0]), tuple(P.P(*w)[0]), col, 1.2, 6)
        sx.tex(rf"$\det[v\ w] = {a:+.2f}$", P.x0 + P.w / 2, 190, 11, col, "center")

# %% jacobian
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
F = lambda x, y: (x * x - y * y, 2 * x * y)  # noqa: E731   z ↦ z²
p = (0.8, 0.5)
a, b, c, d = (float(np.asarray(q)) for q in mf.jacobian(F, np.array(p[0]), np.array(p[1])))
with sx.doc("manifold-jacobian", 420, 220):
    sx.background(t.bg)
    PA = sx.Plot(15, 15, 180, 170, (0.3, 1.3), (0.0, 1.0))
    PB = sx.Plot(225, 15, 180, 170, (-0.2, 1.2), (0.1, 1.4))
    h = 0.12
    for P, M in ((PA, None), (PB, F)):
        for s in np.linspace(-2, 2, 5) * h:
            for xs, ys in ((p[0] + s + 0 * np.linspace(-2, 2, 40) * h, p[1] + np.linspace(-2, 2, 40) * h),
                           (p[0] + np.linspace(-2, 2, 40) * h, p[1] + s + 0 * np.linspace(-2, 2, 40) * h)):
                u, v = (xs, ys) if M is None else M(xs, ys)
                P.line(u, v, col=t.soft, w=0.6, decimate=False)
    q = F(*p)
    e = [(1, 0), (0, 1)]
    for k, (col, img) in enumerate(((t.sky, (a, c)), (t.violet, (b, d)))):
        sx.arrow(tuple(PA.P(*p)[0]), tuple(PA.P(p[0] + 0.3 * e[k][0], p[1] + 0.3 * e[k][1])[0]), col, 1.4, 6)
        sx.arrow(tuple(PB.P(*q)[0]), tuple(PB.P(q[0] + 0.3 * img[0], q[1] + 0.3 * img[1])[0]), col, 1.4, 6)
    sx.arrow((198, 100), (222, 100), t.soft, 0.8, 5)
    sx.tex(rf"$DF = \begin{{pmatrix}} {a:.1f} & {b:.1f} \\ {c:.1f} & {d:.1f} \end{{pmatrix}}$ at $(0.8, 0.5)$",
           210, 205, 10, t.ink, "center")

# %% jacobian_det
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
F = lambda x, y: (x, y ** 3 - (1 - x * x) * y)  # noqa: E731   a fold
n = 140
xs, ys = np.linspace(-1.6, 1.6, n), np.linspace(1.6, -1.6, n)
X, Y = np.meshgrid(xs, ys)
D = mf.jacobian_det(F, X, Y)
with sx.doc("manifold-jacobian-det", 300, 250):
    sx.background(t.bg)
    a = np.tanh(D / 1.5)[..., None]
    pos, neg, bg = np.array([30, 170, 243.]), np.array([107, 103, 238.]), np.array([8, 7, 42.])
    img = np.zeros((n, n, 4), np.uint8)
    img[..., :3] = np.where(a > 0, bg + (pos - bg) * a, bg + (neg - bg) * -a)
    img[..., 3] = 255
    P = sx.Plot(40, 10, 220, 210, (-1.6, 1.6), (-1.6, 1.6))
    sx.image(img, P.x0, P.y0, P.w, P.h, name="det", smooth=True)
    sx.tex(r"$\det DF$ for $F(x,y) = (x,\ y^3 - (1-x^2)\,y)$", 150, 240, 10, t.ink, "center")

# %% curl2
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
alpha = lambda x, y: (-y * np.cos(x), x + np.sin(2 * y) * x * x)  # noqa: E731
n = 120
xs, ys = np.linspace(-1.6, 1.6, n), np.linspace(1.6, -1.6, n)
X, Y = np.meshgrid(xs, ys)
C = mf.curl2(alpha, X, Y)
with sx.doc("manifold-curl2", 300, 250):
    sx.background(t.bg)
    P = sx.Plot(40, 10, 220, 210, (-1.6, 1.6), (-1.6, 1.6))
    a = np.clip(C / np.abs(C).max(), -1, 1)[..., None]
    pos, neg, bg = np.array([30, 170, 243.]), np.array([107, 103, 238.]), np.array([8, 7, 42.])
    img = np.zeros((n, n, 4), np.uint8)
    img[..., :3] = np.where(a > 0, bg + (pos - bg) * a, bg + (neg - bg) * -a)
    img[..., 3] = 255
    sx.image(img, P.x0, P.y0, P.w, P.h, name="curl", smooth=True)
    mf.covector_strokes(P, alpha, n=11, k=3)
    sx.tex(r"$d\alpha = (\partial_x b - \partial_y a)\,dx\wedge dy$ under the strokes of $\alpha$", 150, 240, 10,
           t.ink, "center")

# %% oriented_parallelogram
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
with sx.doc("manifold-oriented-parallelogram", 300, 240):
    sx.background(t.bg)
    P = sx.Plot(10, 10, 280, 210, (-2.6, 3.0), (-1.0, 2.4))
    d1 = mf.oriented_parallelogram(P, (1.6, 0.3), (0.4, 1.3), origin=(-2.3, 0.5))
    d2 = mf.oriented_parallelogram(P, (1.6, 0.3), (0.8, -1.3), origin=(0.4, 0.8))
    sx.tex(rf"$\det = {d1:+.2f}$", 70, 232, 10, t.pos, "center")
    sx.tex(rf"$\det = {d2:+.2f}$", 220, 232, 10, t.neg, "center")

# %% SignedFan
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
P1 = sx.Plot(10, 10, 220, 220, (-2.6, 2.6), (-2.6, 2.6))
fan = mf.SignedFan(P1, v=(2.0, 0.5), r=1.5, theta0=0.35, ghosts=18)
G = sx.Plot(250, 80, 150, 80, (0.35, 0.35 + 2 * np.pi), (-3.2, 3.2))
axis = lambda: sx.line(G.X(0.35), G.Y(0), G.X(0.35 + 2 * np.pi), G.Y(0), stroke=t.soft, width=0.6)  # noqa: E731
sx.background(t.bg)
sx.add(fan, axis, fan.graph(G))
sx.play(fan.sweep(0.35 + 2 * np.pi), duration=2.8, ease="in_out")
sx.Anim("manifold-signed-fan", 420, 240, fps=20).mp4()

# %% covector_strokes
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
with sx.doc("manifold-covector-strokes", 420, 220):
    sx.background(t.bg)
    for k, (alpha, lab) in enumerate([(lambda x, y: (x, y), r"$\alpha = x\,dx + y\,dy$"),
                                      (lambda x, y: (-y, x), r"$\alpha = -y\,dx + x\,dy$")]):
        P = sx.Plot(15 + 205 * k, 10, 190, 180, (-1.5, 1.5), (-1.5, 1.5))
        sx.rect(P.x0, P.y0, P.w, P.h, fill=None, stroke=t.grid, width=0.6)
        mf.covector_strokes(P, alpha, n=11, k=3, ticks=True)
        sx.tex(lab, P.x0 + P.w / 2, 210, 10, t.ink, "center")

# %% FormTiles
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
f = lambda x, y: np.sin(2 * x) * np.cos(1.5 * y)  # noqa: E731
with sx.doc("manifold-form-tiles", 300, 250):
    sx.background(t.bg)
    P = sx.Plot(40, 10, 220, 210, (-1.6, 1.6), (-1.6, 1.6))
    mf.FormTiles(P, f, n=18)()   # a drawing function: called here once; tiles.to(1) pushes it forward in a video
    sx.tex(r"$\sin 2x\,\cos 1.5y\;dx\wedge dy$: colour the sign, opacity the size", 150, 240, 10, t.ink, "center")

# %% PullbackGrid
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
F = lambda x, y: (x, y ** 3 - (1 - x * x) * y)  # noqa: E731
P = sx.Plot(40, 5, 240, 230, (-1.6, 1.6), (-1.6, 1.6))
grid = mf.PullbackGrid(P, F, n=12)
sx.background(t.bg)
sx.add(grid)
sx.play(grid.to(1.0), duration=2.5, ease="in_out")
sx.wait(0.4)
sx.Anim("manifold-pullback-grid", 320, 240, fps=20).mp4()

# %% circulation
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
alpha = lambda x, y: (-y + 0.6 * np.sin(1.5 * y), x + 0.5 * np.sin(2 * x) * y)  # noqa: E731
c = (0.3, 0.2)
hs = np.geomspace(1.6, 0.02, 40)
ratios = [mf.circulation(alpha, c, h) / h ** 2 for h in hs]
limit = float(mf.curl2(alpha, np.array([c[0]]), np.array([c[1]]))[0])
with sx.doc("manifold-circulation", 360, 220):
    sx.background(t.bg)
    P = sx.Plot(50, 15, 280, 160, (np.log10(0.02), np.log10(1.6)), (min(ratios) - 0.1, max(ratios) + 0.1))
    P.frame(xt=[(np.log10(v), f"{v:g}") for v in (0.02, 0.1, 0.5, 1.6)], yt="auto", col=t.soft)
    sx.line(P.X(np.log10(0.02)), P.Y(limit), P.X(np.log10(1.6)), P.Y(limit), stroke=t.soft, width=0.7, dash=[4, 3])
    P.line(np.log10(hs), ratios, col=t.pos, w=1.6, decimate=False)
    sx.tex(rf"$\oint\alpha\,/\,h^2 \to d\alpha = {limit:.3f}$ as the side $h$ shrinks", 190, 208, 10,
           t.ink, "center")

# %% CirculationSquare
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
alpha = lambda x, y: (-y + 0.6 * np.sin(1.5 * y), x + 0.5 * np.sin(2 * x) * y)  # noqa: E731
P = sx.Plot(10, 10, 220, 220, (-1.6, 1.6), (-1.6, 1.6))
sq = mf.CirculationSquare(P, alpha, (0.3, 0.2), h=1.6)
strokes = lambda: mf.covector_strokes(P, alpha, n=12, k=3)  # noqa: E731
readout = lambda: sx.tex(rf"$\oint\alpha\,/\,h^2 = {sq.ratio():.3f}$", 245, 110, 10, t.ink)  # noqa: E731
limit = lambda: sx.tex(rf"$d\alpha = {sq.limit:.3f}$", 245, 132, 10, t.soft)  # noqa: E731
sx.background(t.bg)
sx.add(strokes, sq, readout, limit)
sx.play(sq.shrink(0.08), duration=2.5, ease="in_out")
sx.wait(0.3)
sx.Anim("manifold-circulation-square", 360, 240, fps=20).mp4()
