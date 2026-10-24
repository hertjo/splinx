"""Back from noise, two ways, with the exact score. The same 800 draws of the noise are carried back to the two
moons by the reverse SDE (left: jittery paths, fresh noise every step) and by the probability-flow ODE (right:
smooth, deterministic paths). The bands are the true marginals p_t, the arrows the score ∇log p_t (lengths
compressed); both samplers end with the same split of mass between the moons.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/prob/reverse_generation.py
(writes figs/*.mp4).
"""
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

W, H = 480, 270
t = sm.math_theme()
moons = sp.Cloud.moons(160, noise=0.05, seed=1)
D = sp.Diffusion(moons, sp.Schedule.vp_linear(), kde=0.08)
PL = sx.Plot(10, 25, 225, 225, (-2.6, 2.6), (-2.6, 2.6))
PR = sx.Plot(245, 25, 225, 225, (-2.6, 2.6), (-2.6, 2.6))
sde = sp.ReverseSDE(PL, D, n=800, seed=3, steps=500, trail=0.12, trails_n=60)
ode = sp.ProbabilityFlow(PR, D, n=800, seed=3, steps=500, trail=0.12, trails_n=60)
clock = sx.Value(1.0)
sde.t = ode.t = clock
bands = [sp.DensityEvolution(P, D, clock, levels=6, n=64) for P in (PL, PR)]
arrows = [sp.ScoreField(P, D, clock, n=13, opacity=55) for P in (PL, PR)]
done = sx.Value(0.0)


def labels():
    sx.text("reverse SDE", PL.x0 + 4, 16, 9, t.soft)
    sx.text("probability-flow ODE", PR.x0 + 4, 16, 9, t.soft)
    sx.decimal(clock(), 228, 262, 10, 2, t.ink, anchor="center", prefix=r"$t = $")
    if done() > 0:
        for P, gen in ((PL, sde), (PR, ode)):
            share = (D.data.responsibilities(gen.end()).argmax(1) < 80).mean()
            sx.decimal(100 * share, P.x0 + 8, P.y0 + P.h - 6, 9, 1, t.sky, prefix=r"$\mathrm{upper\ moon:}\ $",
                       suffix=r"$\,\%$")


sx.background(t.bg)
sx.add(*bands, *arrows, sde, ode, labels)
sx.wait(0.6)
sx.play(clock.to(0.4), duration=2.0, ease="in")
sx.play(clock.to(D.t_min), duration=6.5, ease="out")
sx.play(done.to(1.0), duration=0.5)
sx.wait(1.5)
sx.Anim("reverse_generation", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline
