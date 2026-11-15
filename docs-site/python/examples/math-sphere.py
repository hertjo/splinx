# Examples for splinx.math.sphere. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% RiemannSphere
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
with sx.doc("math-sphere-RiemannSphere", 480, 270):
    sx.background(t.bg)
    # the phase colours of (z² − 1)/(z² + 1) on the sphere: zeros at ±1, poles at ±i, 0 (S) and ∞ (N) marked
    R = sm.RiemannSphere(0, 0, 480, 270, f=lambda z: (z**2 - 1) / (z**2 + 1), az=-45, el=12)
    R()

# %% LiftToSphere
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
W, H = 480, 270
R = sm.RiemannSphere(0, 0, W, H, f=lambda z: z**2, az=-60, el=24, lift=0.0, n=40)
sx.background(t.bg)
sx.add(R)
sx.wait(0.3)
sx.play(sm.LiftToSphere(R), duration=2.2)   # every point slides up its projection ray from N
sx.wait(0.4)
sx.Anim("math-sphere-LiftToSphere", W, H, fps=20).mp4(scale=1.3, bg=t.bg)

# %% SphereMap
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
with sx.doc("math-sphere-SphereMap", 480, 270):
    sx.background(t.bg)
    # z² with its net: the colour loop runs twice round 0 (front) and twice round ∞ (back)
    # lint-ok: the 0 / ∞ pole marks are drawn by the sphere itself, right where its net and phase lines meet
    sm.SphereMap(0, 0, 240, 270, lambda z: z**2, az=-60, el=-40)()
    sm.SphereMap(240, 0, 240, 270, lambda z: z**2, az=-60, el=50)()
    sx.text("round 0", 120, 258, 10, t.soft, anchor="center")
    sx.text("round ∞", 360, 258, 10, t.soft, anchor="center")

# %% MobiusFlow
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
W, H = 480, 270
R = sm.RiemannSphere(0, 0, W, H, az=-60, el=24)
flow = sm.MobiusFlow(R, a=-1, b=1, kind="loxodromic", n=160)   # particles spiral out of −1 into 1
sx.background(t.bg)
sx.add(R, flow)
sx.play(flow.run(2.5), duration=2.8)
sx.Anim("math-sphere-MobiusFlow", W, H, fps=20).mp4(scale=1.3, bg=t.bg)

# %% mobius
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
M = np.array([[1, -0.5j], [0.5j, 1]])            # (z − i/2) / (i z/2 + 1)
with sx.doc("math-sphere-mobius", 480, 270):
    sx.background(t.bg)
    P = sx.Plot(0, 0, 480, 270, (-2.4, 2.4), (-1.35, 1.35))
    s = np.linspace(-6, 6, 400)
    for c in np.arange(-2, 2.01, 0.5):            # vertical and horizontal lines map to circles
        for line, col in ((c + 1j * s, t.sky), (s + 1j * c, t.violet)):
            w = sm.mobius(M, line)
            sx.polyline([(P.X(z.real), P.Y(z.imag)) for z in w if abs(z) < 6], stroke=col, width=0.8)
    sx.tex(r"$w = \frac{z - i/2}{iz/2 + 1}$", 14, 30, 13, t.ink, bg=t.bg)

# %% stereo
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
with sx.doc("math-sphere-stereo", 480, 270):
    sx.background(t.bg)
    # side view: points on the unit circle (a meridian) projected from N onto the line z = 0
    P = sx.Plot(20, 20, 440, 230, (-4.0, 4.0), (-1.4, 2.8))
    ang = np.linspace(-np.pi / 2, 3 * np.pi / 2, 200)
    sx.poly([(P.X(np.cos(a)), P.Y(np.sin(a))) for a in ang], closed=True, fill=None, stroke=t.soft, width=1.2)
    sx.line(P.X(-4), P.Y(0), P.X(4), P.Y(0), stroke=t.major, width=0.8)
    N = (P.X(0), P.Y(1))
    for a in np.linspace(-np.pi / 2 - 2.3, -np.pi / 2 + 2.3, 9):
        p3 = np.array([np.cos(a), 0.0, np.sin(a)])
        z = sm.stereo(p3)                          # the complex number it projects to
        sx.line(*N, P.X(z.real), P.Y(0), stroke=t.violet, width=0.6, opacity=60)
        sx.dot(P.X(p3[0]), P.Y(p3[2]), 2.6, col=t.sky)
        sx.dot(P.X(z.real), P.Y(0), 2.6, col=t.lilac)
    sx.dot(*N, 3, col=t.ink); sx.text("N", N[0] + 6, N[1] - 4, 10, t.ink)

# %% stereo_inv
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
R = sm.RiemannSphere(0, 0, 480, 270, az=-60, el=24, grid=True)
with sx.doc("math-sphere-stereo_inv", 480, 270):
    sx.background(t.bg)
    # lint-ok: the 0 / ∞ pole marks are drawn by the sphere itself, right where its net and phase lines meet
    R()
    # a square grid of plane points lifted onto the sphere
    xs = np.linspace(-1.5, 1.5, 13)
    Z = (xs[None, :] + 1j * xs[:, None]).ravel()
    pts, vis = R.project(sm.stereo_inv(Z))
    for (x, y), v in zip(pts, vis):
        if v:
            sx.dot(x, y, 2.0, col=t.sky)
    sx.tex(r"$(x, y) \mapsto \frac{(2x,\,2y,\,|z|^2-1)}{|z|^2+1}$", 14, 30, 12, t.ink)
