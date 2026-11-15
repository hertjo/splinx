# Examples for splinx.math.prob.diffusion. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% Diffusion
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
D = sp.Diffusion(sp.GMM.ring(6, radius=2.0, std=0.2), sp.Schedule.vp_linear())
with sx.doc("math-prob-diffusion-Diffusion", 480, 175):
    sx.background(t.bg)
    for i, s in enumerate([0.0, 0.08, 0.2, 1.0]):
        P = sx.Plot(8 + 118 * i, 30, 110, 110, (-3, 3), (-3, 3))
        sp.density(P, D.marginal(s), levels=7, n=64)             # the exact noised law, a GMM again
        sx.tex(r"$p_{%g}$" % s, P.x0 + 55, 18, 10, t.soft, anchor="center")

# %% ForwardNoising
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
D = sp.Diffusion(sp.Cloud.moons(120, noise=0.05, seed=1), sp.Schedule.vp_linear(), kde=0.08)
with sx.doc("math-prob-diffusion-ForwardNoising", 480, 175):
    sx.background(t.bg)
    for i, s in enumerate([0.0, 0.1, 0.25, 1.0]):
        P = sx.Plot(8 + 118 * i, 30, 110, 110, (-3, 3), (-3, 3))
        fw = sp.ForwardNoising(P, D, n=700, seed=2, grid=56, t=s, r=0.8)   # particles x_t = α x₀ + σ ε
        fw()
        sx.tex(r"$t = %g$" % s, P.x0 + 55, 18, 10, t.soft, anchor="center")

# %% ReverseSDE
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
D = sp.Diffusion(sp.GMM.ring(6, radius=2.0, std=0.2))
with sx.doc("math-prob-diffusion-ReverseSDE", 260, 260):
    sx.background(t.bg)
    P = sx.Plot(15, 15, 230, 230, (-3, 3), (-3, 3))
    sde = sp.ReverseSDE(P, D, n=500, seed=1, steps=150, trail=0.4, trails_n=15)
    sde.t._now = sde.ts[-1]          # the end of generation: t = t_min (in a video, sx.play(sde.run()))
    sde()

# %% ProbabilityFlow
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
D = sp.Diffusion(sp.GMM.ring(6, radius=2.0, std=0.2))
with sx.doc("math-prob-diffusion-ProbabilityFlow", 260, 260):
    sx.background(t.bg)
    P = sx.Plot(15, 15, 230, 230, (-3, 3), (-3, 3))
    ode = sp.ProbabilityFlow(P, D, n=500, seed=1, steps=120, trail=1.0, trails_n=60)
    ode.t._now = ode.ts[-1]          # deterministic paths from the same draws of p₁
    ode()

# %% ScoreField
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
D = sp.Diffusion(sp.GMM.ring(4, radius=1.8, std=0.25))
with sx.doc("math-prob-diffusion-ScoreField", 480, 250):
    sx.background(t.bg)
    for i, s in enumerate([0.05, 0.4]):
        P = sx.Plot(10 + 250 * i, 30, 210, 210, (-3, 3), (-3, 3))
        sp.density(P, D.marginal(s), levels=6, n=64, opacity=60)
        sp.ScoreField(P, D, t=s, n=15)()                       # ∇ log p_t as arrows
        sx.tex(r"$\nabla \log p_t,\ t = %g$" % s, P.x0 + 4, 18, 10, t.soft)

# %% DensityEvolution
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
D = sp.Diffusion(sp.GMM.lattice(2, spacing=2.2, std=0.25))
clock = sx.Value(0.0)
P = sx.Plot(15, 15, 230, 230, (-3, 3), (-3, 3))
view = sp.DensityEvolution(P, D, clock, levels=7)    # redrawn from clock() every frame
sx.background(t.bg)
sx.add(view, lambda: sx.decimal(clock(), 22, 32, 11, 2, t.ink, prefix=r"$t = $"))
sx.play(clock.to(0.6), duration=2.4, ease="in_out")
sx.Anim("math-prob-diffusion-DensityEvolution", 260, 260, fps=20).mp4()

# %% mode_masses
import numpy as np

from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

t = sm.math_theme()
data = sp.GMM([0.5, 0.3, 0.2], [[-1.6, 0.0], [1.6, 0.0], [0.0, 1.8]], 0.05)
D = sp.Diffusion(data)
with sx.doc("math-prob-diffusion-mode_masses", 480, 240):
    sx.background(t.bg)
    P = sx.Plot(10, 20, 210, 210, (-3, 3), (-3, 3))
    gen = sp.ProbabilityFlow(P, D, n=600, seed=2, steps=120)
    m = sp.mode_masses(gen.end(), data.mu)          # how the samples split between the three modes
    sp.particles(P, gen.end(), r=1.0, color=t.lilac)
    B = sx.Plot(290, 30, 170, 170, (-0.6, 2.6), (0, 0.6))
    B.bars([0, 1, 2], data.w, width=0.35, col=t.violet, labels=False)
    B.bars(np.arange(3) + 0.38, m, width=0.35, col=t.sky, fmt="{:.2f}")
    B.frame(xt=[(0.2, "left"), (1.2, "right"), (2.2, "top")], yt="auto")
    sx.text("data weight", 300, 222, 8, t.violet)
    sx.text("sampled mass", 380, 222, 8, t.sky)
