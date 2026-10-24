"""Straighter is cheaper. Flow matching from a Gaussian to the 8-Gaussian ring (the exact marginal velocity, closed
form) bends its paths, because the noise–data pairs it averages over cross. Rectifying — re-pairing each start with
where its path ends and fitting the flow again (here with a kernel estimate of the velocity: an approximation of
what a network would learn) — straightens them: the straightness S drops to nearly 0 and the path energy ∫E|ẋ|² dt
falls towards W₂² between the two ends.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/prob/reflow.py
(writes figs/*.mp4).
"""
from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

W, H = 480, 270
t = sm.math_theme()
P = sx.Plot(110, 5, 260, 260, (-3.2, 3.2), (-3.2, 3.2))
ring = sp.GMM.ring(8, 2.0, 0.2)
x0 = sp.substream(2, "x0").standard_normal((500, 2))
fm = sp.FlowMatching(ring).flow(x0, 80)
rf = sp.RectifiedFlow(x0, fm[-1], bandwidth=0.08)
r1 = rf.paths
r2 = rf.reflow()
stages = [("flow matching", fm), ("reflow 1 (approx.)", r1), ("reflow 2 (approx.)", r2)]
views = [sp.FlowPaths(P, paths, show=70, r=1.1) for _, paths in stages]
stats = [(sp.straightness(p), sp.path_energy(p), sp.ot_exact(p[0], p[-1]).cost) for _, p in stages]


def readout(k):
    name, _ = stages[k]
    S, E, w2 = stats[k]

    def draw():
        sx.text(name, 18, 30, 10, t.ink)
        sx.tex(r"$S = %.3f$" % S, 18, 54, 10, t.soft)
        sx.tex(r"$\int \mathbb{E}|\dot x|^2\,dt = %.3f$" % E, 18, 80, 10, t.soft)
        sx.tex(r"$W_2^2 = %.3f$" % w2, 18, 104, 10, t.sky)
    return draw


sx.background(t.bg)
for k, v in enumerate(views):
    lab = readout(k)
    if k == 0:
        sx.add(v, lab)
    else:
        sx.play(sx.FadeOut(views[k - 1]), sx.FadeOut(prev), sx.FadeIn(v), sx.FadeIn(lab), duration=0.6)
    sx.wait(0.4)
    sx.play(v.run(1.0), duration=3.2, ease="in_out")
    sx.wait(0.8)
    prev = lab
sx.Anim("reflow", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline
