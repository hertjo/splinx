# Examples for splinx.math.manifold.homotopy. Each cell starts with "# %% <name>" and runs on its own.

# %% loop_integral
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
alpha = lambda x, y: (-y / (x * x + y * y), x / (x * x + y * y))  # noqa: E731   the angle form dθ
s = np.linspace(0, 2 * np.pi, 300, endpoint=False)
loops = [(np.c_[1.2 * np.cos(s), 0.8 * np.sin(s)], t.sky),                       # round the origin once
         (np.c_[0.4 * np.cos(2 * s), 0.5 * np.sin(s)] + (1.6, 0.3), t.lilac),     # not round it
         (np.c_[(0.45 + 0.2 * np.cos(s)) * np.cos(2 * s), (0.45 + 0.2 * np.cos(s)) * np.sin(2 * s)], t.violet)]   # twice
with sx.doc("manifold-loop-integral", 360, 240):
    sx.background(t.bg)
    P = sx.Plot(15, 10, 330, 200, (-2.0, 2.4), (-1.3, 1.37))
    sx.dot(float(P.X(0)), float(P.Y(0)), 3, t.ink)
    for k, (L, col) in enumerate(loops):
        sx.poly(P.P(L[:, 0], L[:, 1]), True, fill=None, stroke=col, width=1.3)
        I = mf.loop_integral(alpha, L)
        sx.tex(rf"${I / (2 * np.pi):+.2f}\cdot 2\pi$", 60 + 120 * k, 228, 10, col, "center")
    sx.tex(r"$\oint d\theta$ counts how often a loop winds round the origin", 180, 18, 9, t.soft, "center")

# %% ray_potential
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
alpha = lambda x, y: (2 * x * y + np.cos(x), x * x - np.sin(y))  # noqa: E731   closed: d(x²y + sin x + cos y)
n = 120
xs, ys = np.linspace(-1.5, 1.5, n), np.linspace(1.5, -1.5, n)
X, Y = np.meshgrid(xs, ys)
F = mf.ray_potential(alpha, X, Y, centre=(0, 0))
with sx.doc("manifold-ray-potential", 300, 250):
    sx.background(t.bg)
    P = sx.Plot(40, 10, 220, 210, (-1.5, 1.5), (-1.5, 1.5))
    a = np.tanh(F / np.abs(F).max() * 2)[..., None]
    pos, neg, bg = np.array([30, 170, 243.]), np.array([107, 103, 238.]), np.array([8, 7, 42.])
    img = np.zeros((n, n, 4), np.uint8)
    img[..., :3] = np.where(a > 0, bg + (pos - bg) * a, bg + (neg - bg) * -a)
    img[..., 3] = 255
    sx.image(img, P.x0, P.y0, P.w, P.h, name="pot", smooth=True)
    mf.covector_strokes(P, alpha, n=10, k=3)
    for a in np.linspace(0, 2 * np.pi, 12, endpoint=False):   # the rays the integral runs along
        sx.line(P.X(0), P.Y(0), P.X(1.4 * np.cos(a)), P.Y(1.4 * np.sin(a)), stroke=t.soft, width=0.4, dash=[2, 2])
    sx.tex(r"$f(x) = \int_0^1 \alpha_{sx}(x)\,ds$: the strokes of $\alpha$ are the level lines of $f$", 150, 240, 9,
           t.ink, "center")

# %% SweptRibbon
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
P = sx.Plot(10, 5, 250, 230, (-2.0, 2.0), (-1.85, 1.85))
alpha = lambda x, y: (-y * np.cos(x), x + 0.4 * x * x * y)  # noqa: E731


def Hm(s, tt):
    a = 2 * np.pi * s
    r = 0.6 + 0.8 * tt + 0.25 * np.cos(3 * a) * tt
    return r * np.cos(a) + 0.2 * tt, r * np.sin(a)


rib = mf.SweptRibbon(P, Hm, alpha)
readout = lambda: sx.tex(rf"${rib.difference():+.3f} = {rib.swept():+.3f}$", 270, 120, 10, t.ink)  # noqa: E731
sx.background(t.bg)
sx.add(rib, readout)
sx.play(rib.sweep(1), duration=2.5, ease="in_out")
sx.wait(0.3)
sx.Anim("manifold-swept-ribbon", 360, 240, fps=20).mp4()

# %% CubeLemma
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
f = lambda x, y: np.exp(-((x - .35) ** 2 + (y - .6) ** 2) / .01) - np.exp(-((x - .65) ** 2 + (y - .35) ** 2) / .012)  # noqa: E731
cube = mf.CubeLemma(sx.Plot(60, 10, 180, 180, (0, 1), (0, 1)), f, n=80)
sx.background(t.bg)
sx.add(cube)
for s in (1, 2, 3):
    sx.play(cube.to(s), duration=0.9, ease="in_out")
sx.wait(0.3)
sx.Anim("manifold-cube-lemma", 300, 240, fps=20).mp4()
