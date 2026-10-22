"""Two moons noised two ways, with exact marginals (the data are a Gaussian mixture, so every noised law is one
too). Left, variance preserving: x_t = α x₀ + σ ε with α² + σ² = 1 — the moons shrink into a standard Gaussian.
Right, variance exploding: x_t = x₀ + σ ε with σ growing geometrically — the shape stays put while the noise
swamps it and the cloud spreads far past the frame. The particles are coherent (each keeps its draw), so they move
smoothly and are distributed exactly as the bands.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/prob/forward_noising.py
(writes figs/*.mp4).
"""
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

W, H = 480, 270
t = sm.math_theme()
moons = sp.Cloud.moons(160, noise=0.05, seed=1)
vp = sp.Diffusion(moons, sp.Schedule.vp_linear(), kde=0.08)
ve = sp.Diffusion(moons, sp.Schedule.ve_geometric(0.01, 10.0), kde=0.08)
PL = sx.Plot(10, 25, 225, 225, (-3.2, 3.2), (-3.2, 3.2))
PR = sx.Plot(245, 25, 225, 225, (-3.2, 3.2), (-3.2, 3.2))
left = sp.ForwardNoising(PL, vp, n=1500, seed=2, grid=72)
right = sp.ForwardNoising(PR, ve, n=1500, seed=2, grid=72)
clock = sx.Value(0.0)
left.t, right.t = clock, clock


def labels():
    sx.text("variance preserving", PL.x0 + 4, 16, 9, t.soft)
    sx.text("variance exploding", PR.x0 + 4, 16, 9, t.soft)
    sx.decimal(clock(), 228, 262, 10, 2, t.ink, anchor="center", prefix=r"$t = $")


sx.background(t.bg)
sx.add(left, right, labels)
sx.wait(0.6)
sx.play(clock.to(1.0), duration=7.0, ease="in_out")
sx.wait(0.6)
sx.play(clock.to(0.0), duration=3.0, ease="in_out")
sx.wait(0.4)
sx.Anim("forward_noising", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline
