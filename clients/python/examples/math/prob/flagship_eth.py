"""Flagship — restoring from a degraded observation. Clean data (three tight clusters) are degraded by noise. An
image-to-image Schrödinger bridge starts from the observation: here a toy with the exact posterior p(x₀ | x₁) in
place of a trained network, so restoring is a short bridge from each observation to a posterior draw — against the
long road a diffusion model travels from pure noise. Last, the static Schrödinger bridge between observations and
clean samples: an entropic plan (inset: its coupling matrix) that tightens into the optimal transport plan as σ
falls (the slider sets the final σ).

Run from the app's Script panel to watch it on the timeline, or: python examples/math/prob/flagship_eth.py
(writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

W, H = 480, 270
t = sm.math_theme()
sigma_min = sx.slider("final σ", 0.02, 0.3, 0.03)
clean = sp.GMM([0.4, 0.3, 0.3], [[-1.5, 0.9], [1.5, 0.9], [0.0, -1.4]], [0.03, 0.03, 0.03])
toy = sp.I2SBToy(clean, tau=0.35, sigma=0.2)
x, y = toy.degrade(300, seed=2)

# ---- 1. clean data and their degraded observations
PC = sx.Plot(127, 22, 226, 226, (-2.6, 2.6), (-2.6, 2.6))
deg = sx.Value(0.0)


def degrade():
    sp.density(PC, clean, levels=6, n=64)
    u = deg()
    Z = (1 - u) * x + u * y
    sp.particles(PC, Z, r=1.2, color=sx.lerp_color(t.lilac, t.sky, u))


# ---- 2. restoring: bridges from the observations against generation from noise
PL = sx.Plot(10, 25, 225, 225, (-2.6, 2.6), (-2.6, 2.6))
PR = sx.Plot(245, 25, 225, 225, (-2.6, 2.6), (-2.6, 2.6))
x0 = toy.posterior_sample(y, seed=3)
ts = np.linspace(1.0, 0.0, 61)
br = toy.paths(y, x0, ts, seed=4)
D = sp.Diffusion(clean, sp.Schedule.vp_linear())
gen = sp.ProbabilityFlow(PR, D, n=300, seed=5, steps=200)
k = sx.Value(0.0)
dl = np.linalg.norm(br[-1] - br[0], axis=1).mean()
dr = np.linalg.norm(gen.paths[-1] - gen.paths[0], axis=1).mean()


def restore():
    u = k()
    sp.density(PL, clean, levels=5, n=56, opacity=60)
    sp.density(PR, clean, levels=5, n=56, opacity=60)
    j = u * (len(ts) - 1)
    sp.trails(PL, br, j, length=60, color=t.soft, width=0.5, opacity=55, every=4)
    i0 = min(int(j), len(ts) - 2)
    sp.particles(PL, br[i0] + (br[i0 + 1] - br[i0]) * (j - i0), r=1.3, color=t.sky)
    tt = 1 - u * (1 - D.t_min)
    gen.t._now = tt
    sp.trails(PR, gen.paths, gen._k(tt), length=len(gen.ts), color=t.soft, width=0.5, opacity=45, every=4)
    gen()
    sx.text("from the observation", PL.x0 + 4, 16, 9.5, t.soft)
    sx.text("from noise", PR.x0 + 4, 16, 9.5, t.soft)
    if u > 0.98:
        sx.tex(r"$\mathbb{E}\,|x_0 - x_1| = %.2f$" % dl, PL.x0 + 6, PL.y0 + PL.h - 6, 9.5, t.sky)
        sx.tex(r"$\mathbb{E}\,|x_0 - x_1| = %.2f$" % dr, PR.x0 + 6, PR.y0 + PR.h - 6, 9.5, t.sky)


# ---- 3. the static Schrödinger bridge, σ → 0
PS = sx.Plot(0, 10, 330, 250, (-3.0, 3.0), (-2.3, 2.3))
obs = sp.Cloud(y[:60])
cln = sp.Cloud(clean.sample(60, seed=7))
sb = sp.SchrodingerBridge(obs, cln, sigma_max=1.2, sigma_min=sigma_min, stages=28)
ang = lambda P: np.argsort(np.arctan2(P[:, 1], P[:, 0]))  # noqa: E731
inset = sp.CouplingMatrix(lambda: sb.anneal.P(), 350, 70, 110, 110, rows=ang(obs.x), cols=ang(cln.x))
lines, bridges = sb.lines(PS, width=0.6, max_lines=90), sb.bridges(PS, n=45, opacity=60)


def ends():
    sp.particles(PS, obs.x, r=1.8, color=t.sky)
    sp.particles(PS, cln.x, r=1.8, color=t.violet)
    sx.decimal(sb.sigma(), 350, 210, 11, 3, t.ink, prefix=r"$\sigma = $")


sx.background(t.bg)
sx.add(degrade)
sx.wait(0.8)
sx.play(deg.to(1.0), duration=2.0, ease="in_out")
sx.wait(0.8)
sx.play(sx.FadeOut(degrade), duration=0.6)
sx.add(restore)
sx.play(k.to(1.0), duration=6.0, ease="in_out")
sx.wait(1.5)
sx.play(sx.FadeOut(restore), duration=0.6)
sx.play(*(sx.FadeIn(f) for f in (lines, bridges, ends, inset)), duration=0.6)
sx.play(sb.to(1.0), duration=7.0, ease="in_out")
sx.wait(1.5)
sx.Anim("flagship_eth", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline
