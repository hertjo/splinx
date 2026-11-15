# Examples for splinx.math.prob.ot. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% OTPlan
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
X = np.array([[-2.0, 1.2], [-2.2, 0.4], [-2.0, -0.4], [-2.2, -1.2]])
Y = np.array([[2.0, -1.2], [2.2, -0.4], [2.0, 0.4], [2.2, 1.2]])
C = sp.cost_matrix(X, Y)
a = b = np.full(4, 0.25)
# a hand-made plan: source i to target i, which reverses the order (the lines cross)
naive = sp.OTPlan(np.eye(4) / 4, C, a, b, X=X, Y=Y, method="by hand")
best = sp.ot_exact(X, Y)

W, H = 440, 220
with sx.doc("math-prob-ot-OTPlan", W, H):
    sx.background(t.bg)
    for k, (plan, label) in enumerate([(naive, "a plan by hand"), (best, "the optimal plan")]):
        P = sx.Plot(20 + 210 * k, 40, 190, 150, (-2.8, 2.8), (-1.8, 1.8))
        sp.CouplingLines(P, plan, color=t.lilac, width=1.2)()
        sp.particles(P, X, r=3, color=t.sky)
        sp.particles(P, Y, r=3, color=t.violet)
        sx.text(label, P.x0 + 95, 26, 11, t.ink, anchor="center")
        sx.tex(r"$\langle P, C\rangle = %.2f$" % plan.cost, P.x0 + 95, 208, 10, t.soft, "center")

# %% ot_exact
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
mu = sp.Cloud.crescent(120, 1.2, center=(-2.0, 0.0), seed=4)
nu = sp.Cloud.ring(120, 1.0, 0.05, center=(2.0, 0.0), seed=5)
plan = sp.ot_exact(mu, nu)  # uniform clouds of equal size: an optimal permutation

W, H = 440, 240
with sx.doc("math-prob-ot-ot_exact", W, H):
    sx.background(t.bg)
    P = sx.Plot(0, 0, W, H, (-4.0, 4.0), (-2.2, 2.2))
    sp.CouplingLines(P, plan)()
    sp.particles(P, mu.x, r=1.8, color=t.sky)
    sp.particles(P, nu.x, r=1.8, color=t.violet)
    sx.tex(r"$W_2^2 = %.3f$, dual value $%.3f$" % (plan.cost, plan.dual), 16, 22, 10, t.ink)

# %% sinkhorn
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
xs = np.linspace(-2, 2, 40)
a = sp.GMM([0.5, 0.5], [[-1.0], [0.9]], [0.15, 0.2]).pdf(xs)
b = sp.GMM([0.6, 0.4], [[-0.3], [1.4]], [0.25, 0.05]).pdf(xs)
mu, nu = sp.Cloud(xs, a), sp.Cloud(xs, b)

W, H = 460, 200
with sx.doc("math-prob-ot-sinkhorn", W, H):
    sx.background(t.bg)
    for k, eps in enumerate([1.0, 0.1, 0.005]):
        plan = sp.sinkhorn(mu, nu, eps=eps)
        x0 = 40 + 145 * k
        sp.CouplingMatrix(plan, x0, 40, 115, 115)()
        sx.tex(r"$\varepsilon = %g$" % eps, x0 + 57, 176, 10, t.ink, "center")
        sx.tex(r"$\langle P, C\rangle = %.3f$" % plan.cost, x0 + 57, 192, 9, t.soft, "center")

# %% wasserstein
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
mu = sp.Cloud.moons(80, seed=1)
shifts = np.linspace(0, 3, 7)
ws = [sp.wasserstein(mu, mu.affine(np.eye(2), [s, 0.0])) for s in shifts]

W, H = 400, 240
with sx.doc("math-prob-ot-wasserstein", W, H):
    sx.background(t.bg)
    P = sx.Plot(50, 30, 320, 170, (0, 3.2), (0, 3.2))
    sx.multi([[(P.x0, P.Y(0)), (P.x0 + P.w, P.Y(0))], [(P.x0, P.y0), (P.x0, P.y0 + P.h)]], stroke=t.major, width=0.7)
    sx.line(P.X(0), P.Y(0), P.X(3.2), P.Y(3.2), stroke=t.soft, width=0.8, dash=[4, 3])
    sx.dots(np.c_[P.X(shifts), P.Y(ws)], 3.2, t.sky)
    sx.tex(r"shift $s$", P.x0 + P.w - 30, P.Y(0) + 22, 10, t.soft)
    sx.tex(r"$W_2(\mu, \mu + s e_1) = s$", P.x0 + 12, P.y0 + 24, 11, t.ink)

# %% wp_1d
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
x = sp.GMM([0.5, 0.5], [[-1.3], [0.9]], [0.1, 0.2]).sample(14, seed=1)[:, 0]
y = sp.GMM([0.7, 0.3], [[-0.2], [1.6]], [0.3, 0.05]).sample(14, seed=2)[:, 0]
w1 = sp.wp_1d(x, y, p=1)

W, H = 420, 180
with sx.doc("math-prob-ot-wp_1d", W, H):
    sx.background(t.bg)
    P = sx.Plot(30, 40, 360, 100, (-2.4, 2.4), (0, 1))
    # in one dimension the optimal plan matches the sorted samples in order
    sx.multi([[(P.X(a), P.Y(0.8)), (P.X(b), P.Y(0.2))] for a, b in zip(np.sort(x), np.sort(y))],
             stroke=t.lilac, width=0.8, opacity=70)
    sx.line(P.x0, P.Y(0.8), P.x0 + P.w, P.Y(0.8), stroke=t.major, width=0.7)
    sx.line(P.x0, P.Y(0.2), P.x0 + P.w, P.Y(0.2), stroke=t.major, width=0.7)
    sx.dots(np.c_[P.X(x), np.full(14, P.Y(0.8))], 3, t.sky)
    sx.dots(np.c_[P.X(y), np.full(14, P.Y(0.2))], 3, t.violet)
    sx.tex(r"$W_1 = %.3f$" % w1, 30, 24, 11, t.ink)
    sx.text("sorted samples matched in order", 390, 24, 10, t.soft, anchor="right")

# %% cost_matrix
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
X = sp.Cloud.blobs(8, [(-1.3, 0.0)], std=0.35, seed=1).x
Y = sp.Cloud.blobs(10, [(1.3, 0.0)], std=0.35, seed=2).x
C = sp.cost_matrix(X, Y)  # (8, 10): squared distances

W, H = 440, 220
with sx.doc("math-prob-ot-cost_matrix", W, H):
    sx.background(t.bg)
    P = sx.Plot(10, 30, 200, 170, (-2.4, 2.4), (-2.0, 2.0))
    sx.line(P.X(X[0, 0]), P.Y(X[0, 1]), P.X(Y[3, 0]), P.Y(Y[3, 1]), stroke=t.lilac, width=1.2)
    sp.particles(P, X, r=3, color=t.sky)
    sp.particles(P, Y, r=3, color=t.violet)
    sp.CouplingMatrix(C, 260, 50, 160, 128, marginals=False)()
    sx.rect(260 + 3 * 16, 50, 16, 16, fill=None, stroke=t.lilac, width=1.2)
    sx.tex(r"$C_{ij} = |x_i - y_j|^2$", 340, 200, 11, t.ink, "center")
    sx.text("rows: sources, columns: targets", 340, 36, 9, t.soft, anchor="center")

# %% c_transform
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
x = np.linspace(-1.5, 1.5, 6)
phi = np.array([0.2, -0.3, 0.4, 0.0, -0.2, 0.3])
y = np.linspace(-2, 2, 200)
C = sp.cost_matrix(x, y)
psi = sp.c_transform(phi, C)  # psi(y) = min_i C(x_i, y) - phi_i

W, H = 420, 240
with sx.doc("math-prob-ot-c_transform", W, H):
    sx.background(t.bg)
    P = sx.Plot(30, 30, 360, 180, (-2, 2), (-0.6, 1.6))
    curves = []
    for i in range(len(x)):
        keep = C[i] - phi[i] <= 1.6  # the part of each parabola inside the plot
        curves.append(np.c_[P.X(y[keep]), P.Y(C[i, keep] - phi[i])])
    sx.multi(curves, stroke=t.violet, width=0.8, fill=None, opacity=60)
    sx.poly(np.c_[P.X(y), P.Y(psi)], stroke=t.sky, width=2.0, fill=None)
    sx.tex(r"parabolas $C(x_i, y) - \varphi_i$", 40, 22, 10, t.violet)
    sx.tex(r"$\varphi^c(y) = \min_i\, C(x_i, y) - \varphi_i$", 40, 228, 11, t.sky)

# %% sqrtm_psd
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
S = np.array([[2.2, 0.9], [0.9, 0.8]])
R = sp.sqrtm_psd(S)  # R symmetric, R @ R = S
th = np.linspace(0, 2 * np.pi, 97)
circle = np.c_[np.cos(th), np.sin(th)]

W, H = 360, 240
with sx.doc("math-prob-ot-sqrtm_psd", W, H):
    sx.background(t.bg)
    P = sx.Plot(60, 10, 240, 210, (-2.0, 2.0), (-1.75, 1.75))
    for M, col, w in [(np.eye(2), t.soft, 0.8), (R, t.sky, 1.6), (S, t.violet, 1.6)]:
        E = circle @ M.T
        sx.poly(np.c_[P.X(E[:, 0]), P.Y(E[:, 1])], stroke=col, width=w, fill=None)
    sx.tex(r"unit circle under $S^{1/2}$", 16, 222, 10, t.sky)
    sx.tex(r"$S = S^{1/2} S^{1/2}$", 250, 222, 10, t.violet)
    sx.tex(r"$|S^{1/2}S^{1/2} - S| = %.0e$" % np.abs(R @ R - S).max(), 16, 20, 9, t.soft)

# %% w2_gaussian
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
m1, S1 = np.array([-1.4, 0.0]), np.array([[0.5, 0.2], [0.2, 0.3]])
m2, S2 = np.array([1.4, 0.2]), np.array([[0.25, -0.15], [-0.15, 0.6]])
w2 = sp.w2_gaussian(m1, S1, m2, S2)
# compare with the exact plan between samples of the two laws
g = np.random.default_rng(0)
x = g.multivariate_normal(m1, S1, 200)
y = g.multivariate_normal(m2, S2, 200)
emp = sp.wasserstein(x, y)

W, H = 420, 240
with sx.doc("math-prob-ot-w2_gaussian", W, H):
    sx.background(t.bg)
    P = sx.Plot(0, 20, W, 200, (-3.2, 3.2), (-1.6, 1.6))
    sp.particles(P, x, r=1.2, color=t.sky, opacity=60)
    sp.particles(P, y, r=1.2, color=t.violet, opacity=60)
    for m, S, col in [(m1, S1, t.sky), (m2, S2, t.violet)]:
        for r in (1, 2):
            E = sp.ellipse_points(m, S, r)
            sx.poly(np.c_[P.X(E[:, 0]), P.Y(E[:, 1])], stroke=col, width=1.2, fill=None)
    sx.tex(r"$W_2 = %.3f$ (closed form)" % w2, 16, 22, 10, t.ink)
    sx.tex(r"$W_2 \approx %.3f$ (200 samples each)" % emp, 16, 228, 10, t.soft)

# %% brenier_gaussian
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
m1, S1 = np.array([-1.3, 0.0]), np.array([[0.45, 0.0], [0.0, 0.2]])
m2, S2 = np.array([1.3, 0.1]), np.array([[0.2, 0.15], [0.15, 0.5]])
A, b = sp.brenier_gaussian(m1, S1, m2, S2)  # T(x) = A x + b
g = np.mgrid[-1.6:1.61:0.8, -1.6:1.61:0.8].reshape(2, -1).T
src = m1 + g @ np.linalg.cholesky(S1).T
src = src[(g ** 2).sum(1) <= 2.6]
dst = src @ A.T + b

W, H = 420, 240
with sx.doc("math-prob-ot-brenier_gaussian", W, H):
    sx.background(t.bg)
    P = sx.Plot(0, 10, W, 220, (-3.0, 3.0), (-1.57, 1.57))
    for m, S, col in [(m1, S1, t.sky), (m2, S2, t.violet)]:
        E = sp.ellipse_points(m, S, 2)
        sx.poly(np.c_[P.X(E[:, 0]), P.Y(E[:, 1])], stroke=col, width=1.2, fill=None)
    for p, q in zip(src, dst):
        sx.arrow((P.X(p[0]), P.Y(p[1])), (P.X(q[0]), P.Y(q[1])), col=t.lilac, w=0.6, head=3.5, opacity=70)
    sp.particles(P, src, r=2, color=t.sky)
    sp.particles(P, dst, r=2, color=t.violet)
    sx.tex(r"$T(x) = Ax + b$, $A = A^\top \succ 0$", 16, 22, 10, t.ink)

# %% gaussian_geodesic
import numpy as np
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp
from splinx.anim.morphs import lerp_color

t = sm.math_theme()
m1, S1 = np.array([-2.0, 0.0]), np.array([[0.5, 0.0], [0.0, 0.05]])
m2, S2 = np.array([2.0, 0.0]), np.array([[0.05, 0.0], [0.0, 0.5]])

W, H = 440, 200
with sx.doc("math-prob-ot-gaussian_geodesic", W, H):
    sx.background(t.bg)
    P = sx.Plot(0, 20, W, 160, (-3.3, 3.3), (-1.2, 1.2))
    for s in np.linspace(0, 1, 6):
        m, S = sp.gaussian_geodesic(m1, S1, m2, S2, s)
        E = sp.ellipse_points(m, S, 1.6)
        sx.poly(np.c_[P.X(E[:, 0]), P.Y(E[:, 1])], stroke=lerp_color(t.sky, t.violet, s), width=1.6, fill=None)
        sx.tex("$t = %.1f$" % s, float(P.X(m[0])), 192, 9, t.soft, "center")
    sx.tex(r"the $W_2$ geodesic between two Gaussians", 16, 22, 10, t.ink)
