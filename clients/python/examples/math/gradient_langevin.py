"""Gradients, descent and Langevin dynamics. Left: level sets of a two-well landscape with its gradient field; dots
slide downhill along x′ = −∇f (rk4), each into the well of its basin, crossing every level set at a right angle.
Then a Gaussian mixture: its score ∇log p as arrows over the level sets of log p, and particles that follow the
score with noise (Langevin dynamics) spread from a uniform cloud into the mixture. Right: the density as a surface
with its contours lifted and projected onto the floor.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/gradient_langevin.py (writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx
import splinx.math as sm

W, H = 480, 270
t = sm.math_theme()
P = sx.Plot(12, 12, 246, 246, (-3, 3), (-3, 3))


def well(x, y):
    return 0.25 * (x**2 - 2.2) ** 2 + 0.9 * y**2 + 0.25 * x


gm = sm.prob.GMM([0.4, 0.35, 0.25], [(-1.2, -0.7), (1.1, 0.9), (1.1, -1.3)], [0.55**2, 0.7**2, 0.5**2])
logp, density = sm.planar(gm.logpdf), sm.planar(gm.pdf)
rng = np.random.default_rng(2)
descent = sm.GradientFlow(P, well, starts=rng.uniform(-2.8, 2.8, (36, 2)), dt=0.02, duration=6.0, trail=1.5)
langevin = sm.GradientFlow(P, field=gm, starts=rng.uniform(-2.9, 2.9, (320, 2)), noise=1.0, dt=0.01,
                           duration=6.0, trail=0.0, r=1.6)


def landscape():
    sm.level_sets(P, well, levels=12, width=0.9)
    sm.gradient_field(P, well, n=13, opacity=55)


def mixture():
    sm.level_sets(P, logp, levels=np.log(np.linspace(0.008, 0.13, 9)), width=0.9)
    sm.gradient_field(P, field=gm, n=13, opacity=50)


def surface():
    S = sx.Scene3D(208, 210, az=-58, el=30, box=((-3, 3), (-3, 3), (-0.12, 0.17)), aspect=(1, 1, 0.55),
                   ox=266, oy=30)
    sm.surface_with_levels(S, density, levels=7, n=72)


sx.background(t.bg)
sx.add(landscape, descent)
sx.wait(0.4)
sx.play(descent.run(5.0), duration=5.0)
sx.wait(0.6)
sx.play(sx.FadeOut(landscape), sx.FadeOut(descent), duration=0.6)
sx.play(sx.FadeIn(mixture), sx.FadeIn(langevin), duration=0.6)
sx.add(surface)
sx.play(langevin.run(5.5), duration=7.0)
sx.wait(1.0)
sx.Anim("gradient_langevin", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline
