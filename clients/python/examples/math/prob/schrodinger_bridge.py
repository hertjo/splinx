"""Schrödinger bridges, from blur to transport. Between a crescent and a ring, the Schrödinger bridge with a
Brownian reference of diffusion σ couples the two by an entropic plan (ε = 2σ²) and joins its pairs by Brownian
bridges. As σ falls the plan's lines thin out to the optimal transport plan and the bridges straighten into
McCann's straight paths. Then the image-to-image toy: degraded observations (sky) are restored by bridges back to
draws of the exact posterior — short paths — while generating from noise (right, the probability-flow ODE)
travels much further.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/prob/schrodinger_bridge.py
(writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

W, H = 480, 270
t = sm.math_theme()
P = sx.Plot(0, 0, W, H, (-4.6, 4.6), (-2.6, 2.6))
mu = sp.Cloud.crescent(70, 1.2, center=(-2.0, 0.0), seed=4)
nu = sp.Cloud.ring(70, 1.0, 0.04, center=(2.0, 0.0), seed=5)
sb = sp.SchrodingerBridge(mu, nu, sigma_max=1.2, sigma_min=0.03, stages=28)
ends = lambda: (sp.particles(P, mu.x, r=1.8, color=t.sky), sp.particles(P, nu.x, r=1.8, color=t.violet))  # noqa


def readout():
    sx.decimal(sb.sigma(), 18, 28, 11, 3, t.ink, prefix=r"$\sigma = $")


# ---- the I2SB toy
clean = sp.GMM([0.4, 0.3, 0.3], [[-1.5, 0.9], [1.5, 0.9], [0.0, -1.4]], [0.03, 0.03, 0.03])
toy = sp.I2SBToy(clean, tau=0.35, sigma=0.2)
PL = sx.Plot(10, 25, 225, 225, (-2.4, 2.4), (-2.4, 2.4))
PR = sx.Plot(245, 25, 225, 225, (-2.4, 2.4), (-2.4, 2.4))
x, y = toy.degrade(300, seed=2)
x0 = toy.posterior_sample(y, seed=3)
ts = np.linspace(1.0, 0.0, 61)
br = toy.paths(y, x0, ts, seed=4)
D = sp.Diffusion(clean, sp.Schedule.vp_linear())
gen = sp.ProbabilityFlow(PR, D, n=300, seed=5, steps=200)
k = sx.Value(0.0)


def i2sb():
    u = k()
    sp.density(PL, clean, levels=5, n=56, opacity=60)
    sp.density(PR, clean, levels=5, n=56, opacity=60)
    j = u * (len(ts) - 1)
    sp.trails(PL, br, j, length=60, color=t.soft, width=0.5, opacity=55, every=5)
    i0 = min(int(j), len(ts) - 2)
    Z = br[i0] + (br[i0 + 1] - br[i0]) * (j - i0)
    sp.particles(PL, Z, r=1.3, color=t.sky)
    tt = 1 - u * (1 - D.t_min)
    gen.t._now = tt
    gen()
    jj = gen._k(tt)
    sp.trails(PR, gen.paths, jj, length=len(gen.ts), color=t.soft, width=0.5, opacity=45, every=5)
    sx.text("from the observation", PL.x0 + 4, 16, 9, t.soft)
    sx.text("from noise", PR.x0 + 4, 16, 9, t.soft)
    if u > 0.98:
        dl = np.linalg.norm(br[-1] - br[0], axis=1).mean()
        dr = np.linalg.norm(gen.paths[-1] - gen.paths[0], axis=1).mean()
        sx.tex(r"$\mathbb{E}\,|x_0 - x_1| = %.2f$" % dl, PL.x0 + 6, PL.y0 + PL.h - 6, 9, t.sky)
        sx.tex(r"$\mathbb{E}\,|x_0 - x_1| = %.2f$" % dr, PR.x0 + 6, PR.y0 + PR.h - 6, 9, t.sky)


lines, bridges = sb.lines(P, width=0.5, max_lines=90), sb.bridges(P, n=40, opacity=55)
sx.background(t.bg)
sx.add(lines, bridges, ends, readout)
sx.wait(0.6)
sx.play(sb.to(1.0), duration=6.0, ease="in_out")
sx.wait(0.8)
sx.play(sx.FadeOut(lines), sx.FadeOut(bridges), sx.FadeOut(ends), sx.FadeOut(readout), duration=0.6)
sx.add(i2sb)
sx.wait(0.4)
sx.play(k.to(1.0), duration=5.0, ease="in_out")
sx.wait(1.2)
sx.Anim("schrodinger_bridge", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline
