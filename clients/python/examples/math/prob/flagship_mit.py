"""Flagship — noise and back. A spiral melts into Gaussian noise under the variance-preserving diffusion (exact
marginals as bands, coherent particles). Generation runs it backwards from the same noise draws two ways: the
reverse SDE (jittery) and the probability-flow ODE (smooth), the score field ∇log p_t growing as the data come
back. Last, flow matching from noise to the spiral: averaging over independent noise–data pairs bends the paths,
optimal-transport pairs keep them straight — and straighter is cheaper: the path energy drops to W₂².

Run from the app's Script panel to watch it on the timeline, or: python examples/math/prob/flagship_mit.py
(writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

W, H = 480, 270
t = sm.math_theme()
spiral = sp.Cloud.spiral(150, turns=1.4, radius=2.0, noise=0.04, seed=1)
data = sp.GMM.fit_cloud(spiral, 0.07)
D = sp.Diffusion(data, sp.Schedule.vp_linear())

# ---- 1. forward: the spiral melts
PC = sx.Plot(127, 22, 226, 226, (-2.6, 2.6), (-2.6, 2.6))
forward = sp.ForwardNoising(PC, D, n=1400, seed=2, grid=72)

# ---- 2. back: reverse SDE and probability-flow ODE from the same draws
PL = sx.Plot(10, 25, 225, 225, (-2.6, 2.6), (-2.6, 2.6))
PR = sx.Plot(245, 25, 225, 225, (-2.6, 2.6), (-2.6, 2.6))
clock = sx.Value(1.0)
sde = sp.ReverseSDE(PL, D, n=700, seed=3, steps=400, trail=0.1, trails_n=50)
ode = sp.ProbabilityFlow(PR, D, n=700, seed=3, steps=400, trail=0.1, trails_n=50)
sde.t = ode.t = clock
back = [sp.DensityEvolution(P, D, clock, levels=6, n=60) for P in (PL, PR)]
arrows = [sp.ScoreField(P, D, clock, n=12, opacity=60) for P in (PL, PR)]

# ---- 3. flow matching: curved against straight
x0 = sp.substream(4, "fm").standard_normal((400, 2))
x1 = data.sample(400, seed=5)
fm_paths = sp.FlowMatching(data).flow(x0, 60)
a, b = sp.ot_pairs(x0, x1)
ts = np.linspace(0, 1, 61)[:, None, None]
ot_paths = (1 - ts) * a[None] + ts * b[None]
curved, straight = sp.FlowPaths(PL, fm_paths, show=70), sp.FlowPaths(PR, ot_paths, show=70)
E_fm, E_ot = sp.path_energy(fm_paths), sp.path_energy(ot_paths)
W2 = sp.ot_exact(x0, x1).cost


def tclock(v):
    def draw():
        sx.decimal(v(), 240, 262, 10, 2, t.ink, anchor="center", prefix=r"$t = $")
    return draw


def caption(left, right=None):
    def draw():
        if right is None:
            sx.text(left, 240, 16, 9.5, t.soft, anchor="center")
        else:
            sx.text(left, PL.x0 + 4, 16, 9.5, t.soft)
            sx.text(right, PR.x0 + 4, 16, 9.5, t.soft)
    return draw


def energies():
    sx.tex(r"$\int \mathbb{E}|\dot x|^2\,dt = %.2f$" % E_fm, PL.x0 + 6, PL.y0 + PL.h - 4, 9.5, t.lilac)
    sx.tex(r"$\int \mathbb{E}|\dot x|^2\,dt = %.2f = W_2^2$" % E_ot, PR.x0 + 6, PR.y0 + PR.h - 4, 9.5, t.sky)


sx.background(t.bg)
cap1, clk1 = caption("noise: variance preserving"), tclock(forward.t)
sx.add(forward, cap1, clk1)
sx.wait(0.8)
sx.play(forward.to(1.0), duration=5.0, ease="in_out")
sx.wait(0.4)
sx.play(sx.FadeOut(forward), sx.FadeOut(cap1), sx.FadeOut(clk1), duration=0.6)

cap2, clk2 = caption("reverse SDE", "probability-flow ODE"), tclock(clock)
sx.play(*(sx.FadeIn(f) for f in (*back, *arrows, sde, ode, cap2, clk2)), duration=0.6)
sx.play(clock.to(0.4), duration=2.0, ease="in")
sx.play(clock.to(D.t_min), duration=6.5, ease="out")
sx.wait(1.0)
sx.play(*(sx.FadeOut(f) for f in (*back, *arrows, sde, ode, cap2, clk2)), duration=0.6)

cap3 = caption("flow matching: independent pairs", "optimal-transport pairs")
sx.play(sx.FadeIn(curved), sx.FadeIn(straight), sx.FadeIn(cap3), duration=0.6)
sx.play(curved.run(), straight.run(), duration=4.0, ease="in_out")
sx.add(energies)
sx.wait(3.0)
sx.Anim("flagship_mit", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline
