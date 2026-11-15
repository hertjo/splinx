# Examples for splinx.math.manifold.bump. Each cell starts with "# %% <name>" and runs on its own.

# %% flat_exp
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
with sx.doc("manifold-flat-exp", 360, 220):
    sx.background(t.bg)
    P = sx.Plot(40, 20, 290, 160, (-1.0, 3.0), (-0.05, 0.8))
    P.frame(xt=[(-1, "$-1$"), (0, "0"), (1, "1"), (2, "2"), (3, "3")], yt=[(0, "0"), (0.5, "0.5")], col=t.soft)
    x = np.linspace(-1, 3, 400)
    sx.polyline(P.P(x, mf.flat_exp(x)), stroke=t.pos, width=1.8)
    sx.tex(r"$f(t) = e^{-1/t}$ for $t > 0$, $0$ for $t \le 0$", 185, 205, 10, t.ink, "center")
    sx.text("flat at 0: every derivative vanishes", 120, 40, 9, t.soft, bg=t.bg)

# %% smooth_step
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
with sx.doc("manifold-smooth-step", 360, 220):
    sx.background(t.bg)
    P = sx.Plot(40, 20, 290, 160, (-0.5, 1.5), (-0.1, 1.15))
    P.frame(xt=[(0, "0"), (1, "1")], yt=[(0, "0"), (1, "1")], col=t.soft)
    x = np.linspace(-0.5, 1.5, 400)
    sx.polyline(P.P(x, mf.flat_exp(x)), stroke=t.soft, width=0.9, dash=[4, 3])
    sx.polyline(P.P(x, mf.flat_exp(1 - x)), stroke=t.soft, width=0.9, dash=[4, 3])
    sx.polyline(P.P(x, mf.smooth_step(x)), stroke=t.pos, width=1.8)
    sx.tex(r"$g(t) = \dfrac{f(t)}{f(t) + f(1-t)}$", 185, 205, 10, t.ink, "center")

# %% radial_bump
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
with sx.doc("manifold-radial-bump", 360, 220):
    sx.background(t.bg)
    n = 160
    g = np.linspace(-2, 2, n)
    X, Y = np.meshgrid(g, g)
    Z = mf.radial_bump(np.hypot(X, Y), 0.7, 1.6)
    pos = np.array([30, 170, 243], float)
    bg = np.array([8, 7, 42], float)
    img = np.zeros((n, n, 4), np.uint8)
    img[..., :3] = bg + (pos - bg) * Z[..., None]
    img[..., 3] = 255
    sx.image(img, 20, 20, 170, 170, name="bump", smooth=True)
    P = sx.Plot(210, 30, 130, 150, (0, 2), (-0.05, 1.1))
    P.frame(xt=[(0, "0"), (0.7, "$r_0$"), (1.6, "$r_1$")], yt=[(0, "0"), (1, "1")], col=t.soft)
    r = np.linspace(0, 2, 200)
    sx.polyline(P.P(r, mf.radial_bump(r, 0.7, 1.6)), stroke=t.pos, width=1.8)
    sx.text("1 inside r₀, 0 outside r₁", 105, 208, 9, t.soft, anchor="center")

# %% standard_bump
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
with sx.doc("manifold-standard-bump", 360, 220):
    sx.background(t.bg)
    P = sx.Plot(40, 20, 290, 160, (-1.6, 1.6), (-0.05, 1.1))
    P.frame(xt=[(-1, "$-1$"), (0, "0"), (1, "1")], yt=[(0, "0"), (1, "1")], col=t.soft)
    s = np.linspace(-1.6, 1.6, 400)
    y = mf.standard_bump(s)
    sx.poly(np.r_[P.P(s, y), P.P(s[::-1], 0 * s)], True, fill=t.pos, stroke=None, opacity=25)
    sx.polyline(P.P(s, y), stroke=t.pos, width=1.8)
    sx.tex(r"$\psi(s) = \exp\!\left(1 - \frac{1}{1-s^2}\right)$, support $[-1, 1]$", 185, 205, 10, t.ink, "center")

# %% PartitionOfUnity
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
pu = mf.PartitionOfUnity.interval([-2, -0.5, 1, 2.4], [1.2, 1.1, 1.3, 1.1])
cols = [t.sky, t.violet, t.lilac, "#2FD3C9"]
with sx.doc("manifold-partition-of-unity", 400, 240):
    sx.background(t.bg)
    x = np.linspace(-3, 3.4, 500)
    P1 = sx.Plot(40, 15, 340, 80, (-3, 3.4), (-0.05, 1.1))
    P2 = sx.Plot(40, 125, 340, 80, (-3, 3.4), (-0.05, 1.1))
    R, Wt = pu.raw(x), np.nan_to_num(pu.weights(x))
    for i in range(pu.k):
        sx.polyline(P1.P(x, R[:, i]), stroke=cols[i], width=1.4)
    lo = np.zeros_like(x)
    for i in range(pu.k):   # the weights stacked: they always add up to 1
        hi = lo + Wt[:, i]
        sx.poly(np.r_[P2.P(x, hi), P2.P(x[::-1], lo[::-1])], True, fill=cols[i], stroke=None, opacity=75)
        lo = hi
    sx.text("raw bumps ψᵢ", 40, 12, 9, t.soft)
    sx.text("ρᵢ = ψᵢ / Σψⱼ, stacked: Σρᵢ = 1", 40, 122, 9, t.soft)
    sx.line(P2.X(-3), P2.Y(0), P2.X(3.4), P2.Y(0), stroke=t.soft, width=0.6)

# %% StackedBumps
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
pu = mf.PartitionOfUnity.circle(4, offset=0.4)
ring = mf.StackedBumps(160, 112, 52, pu, [t.sky, t.violet, t.lilac, t.deep], h=24)
sx.background(t.bg)
sx.add(ring)
sx.play(ring.rise(1), duration=1.0, ease="in_out")
sx.play(ring.normalise(1), duration=1.4, ease="in_out")
sx.wait(0.4)
sx.Anim("manifold-stacked-bumps", 320, 224, fps=20).mp4()

# %% BumpBuild
from splinx import draw as sx
import splinx.math as sm
import splinx.math.manifold as mf

t = sm.math_theme()
P = sx.Plot(40, 20, 260, 150, (-0.4, 1.4), (-0.1, 1.15))
axes = lambda: (sx.line(P.X(-0.4), P.Y(0), P.X(1.4), P.Y(0), stroke=t.soft, width=0.6),  # noqa: E731
                sx.line(P.X(0), P.Y(-0.1), P.X(0), P.Y(1.15), stroke=t.soft, width=0.6))
build = mf.BumpBuild(P)
sx.background(t.bg)
sx.add(axes, build)
sx.play(build.to(1), duration=0.9)
sx.play(build.to(2), duration=0.6)
sx.play(build.to(3), duration=1.0, ease="in_out")
sx.wait(0.4)
sx.Anim("manifold-bump-build", 340, 190, fps=20).mp4()
