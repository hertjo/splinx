"""Diffusion on categories. Left: the Wright–Fisher diffusion on Δ² — particles start near e₁ and relax until they
are spread like Dir(α) (its stationary law, whose bands fade in). Right: an absorbing chain corrupts three
categories into a mask state, the top vertex of Δ³: every distribution over the three tokens slides straight to the
mask. Last, the Dirichlet flow-matching path: uniform at t = 0, concentrating on the vertices as t grows.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/prob/categorical_diffusion.py
(writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

W, H = 480, 270
t = sm.math_theme()
T = sp.Ternary(130, 150, 210, labels=("$e_1$", "$e_2$", "$e_3$"), grid=4)
alpha = np.array([2.0, 3.0, 1.5])
ts = np.linspace(0, 10, 501)
x0 = sp.Dirichlet([40.0, 2.0, 2.0]).sample(600, seed=1)
wf = sp.WrightFisher(alpha, x0, ts, seed=2)
clock, stat, fm, fm_on = sx.Value(0.0), sx.Value(0.0), sx.Value(0.0), sx.Value(0.0)

mask = sp.CategoricalCTMC(3, "absorbing", rate=0.28)
p0 = sp.Dirichlet([1.2, 1.2, 1.2]).sample(160, seed=3)
dp = sp.DirichletPath(3)


def left():
    if fm_on() > 0:
        T.bands(lambda p: dp.pdf(p, fm()), levels=9, n=56, vmax=6.0)
        return
    if stat() > 0:
        T.bands(wf.stationary.pdf, levels=8, n=48, opacity=100 * stat())
    T.points(wf.at(clock()), r=1.1, color=t.lilac)


def masked(tet):
    P = mask.marginal(p0, clock())
    Q, _ = tet.pt(P)
    Q0, _ = tet.pt(mask.marginal(p0, 0.0))
    sx.multi([[a, b] for a, b in zip(Q0, Q)], stroke=t.soft, width=0.5, fill=None, opacity=35)
    sp.particles(None, Q, r=1.5, color=t.sky, clip=False)


tet = sp.Tetrahedron(355, 150, 190, az=-25, el=12, labels=("$e_1$", "$e_2$", "$e_3$", r"$\mathrm{mask}$"),
                     points=masked)


def readout():
    if fm_on() > 0:
        sx.decimal(fm(), 24, 30, 11, 1, t.ink, prefix=r"$t = $")
    else:
        sx.decimal(clock(), 24, 30, 11, 1, t.ink, prefix=r"$t = $")


sx.background(t.bg)
sx.add(left, T, tet, readout)
sx.wait(0.5)
sx.play(clock.to(10.0), tet.turn(30), duration=7.0, ease="linear")
sx.play(stat.to(1.0), duration=1.0)
sx.wait(0.8)
sx.play(sx.FadeOut(tet), fm_on.set(1.0), duration=0.6)
sx.play(fm.to(12.0), duration=4.0, ease="in")
sx.wait(0.8)
sx.Anim("categorical_diffusion", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline
