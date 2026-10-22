"""Flagship — transport on simplices. A distribution over three tokens is a point of the triangle Δ²: Dirichlet laws
on it, then two ways from one law to another (the straight mixture and the Fisher–Rao geodesic). A token coded
coarse-to-fine lives on a product of simplices: on the prism Δ² × Δ¹ prior particles follow the exact autonomous
field of Beckmann transport (cluster schedule (1 − t)⁵, word (1 − t)¹, σ = 0.55) and settle on a cluster edge before
a word. On the 3-3 duoprism Δ² × Δ² of nine words, the particles enter their cluster's word triangle (violet) and
then resolve a word (sky), while the interpolant towards "network" commits to its cluster at t*₁ and to the word
at t*₂ (J. Herter, "Discrete Beckmann Transport on Products of Simplices", Prop. 3.3, Thm. 4.5).

Run from the app's Script panel to watch it on the timeline, or: python examples/math/prob/flagship_dartmouth.py
(writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

W, H = 480, 270
t = sm.math_theme()

# ---- 1. Dirichlet laws on Δ², then the two geodesics
T = sp.Ternary(240, 152, 220, labels=("$e_1$", "$e_2$", "$e_3$"), grid=0)
alpha = sx.Value([5.0, 5.0, 5.0])
bend, show, move = sx.Value(0.0), sx.Value(0.0), sx.Value(0.0)
p, q = np.array([0.70, 0.28, 0.02]), np.array([0.02, 0.28, 0.70])
u = np.linspace(0, 1, 48)
T_fr = sp.Ternary(240, 152, 220, labels=None, grid=6, geometry="fisher_rao")
T_eu = sp.Ternary(240, 152, 220, labels=None, grid=6)
grid_e, grid_f = T_eu.grid_lines(), T_fr.fisher_rao_lines(m=48)
n = 6  # family k: the straight line p_k = i/n bends into the Fisher–Rao line at distance (n − i)π/2n from e_k
pairs = [(grid_e[k * (n - 1) + i - 1], grid_f[k * (n - 1) + n - i - 1]) for k in range(3) for i in range(1, n)]


def dirichlet():
    d = sp.Dirichlet(alpha())
    T.bands(d.pdf, levels=8, n=56)


def geodesics():
    b = bend()
    lines = [(1 - b) * np.linspace(e[0], e[-1], 48) + b * f for e, f in pairs]
    sx.multi(lines, stroke=t.major, width=0.7, fill=None)
    s = show()
    if s > 0:
        T.curve(p + (q - p) * u[:, None], color=t.soft, width=1.4, dash=[4, 3], opacity=100 * s)
        T.curve(sp.fisher_rao_geodesic(p, q, u), color=t.sky, width=2.0, opacity=100 * s)
        m = move()
        T.points(np.array([p + (q - p) * m]), r=3.0, color=t.soft)
        T.points(sp.fisher_rao_geodesic(p, q, np.array([m])), r=3.2, color=t.sky)
        T.points(np.array([p, q]), r=2.8, color=t.ink)


# ---- 2. the prism Δ² × Δ¹: the exact field, coarse first
prism = sp.ProductSimplex((3, 2), 240, 140, 95)
Fp = sp.DBTMField((3, 2), a=(5, 1), sigma=0.55)
view_p = sp.CoarseToFine(prism, Fp, n=240, seed=2, r=1.4, trails=0.1)

# ---- 3. the duoprism Δ² × Δ²: nine words, three clusters
words = ["flow", "stream", "current", "map", "chart", "atlas", "model", "network", "graph"]
code = sp.HierarchicalCode((3, 3), words)
F = sp.DBTMField((3, 3), a=(5, 1), sigma=0.55)
duo = sp.ProductSimplex((3, 3), 170, 146, 98)
view_d = sp.CoarseToFine(duo, F, n=60, seed=1)
PC = sx.Plot(338, 52, 120, 86, (0, 1), (0, 1))
tcur = sx.Value(0.0)
commit = sp.CommitmentPlot(PC, F, t=tcur)
# one prior draw whose projection lands near the polytope, so the whole interpolant stays in view
x0 = next(z for z in (sp.substream(9, "interp", i).standard_normal(6) * 0.55 for i in range(500))
          if F.project(z).min() > -0.15)
target = code.vertex("network")
ts = np.linspace(0, 0.999, 200)
alph = np.stack([(1 - ts) ** 5] * 3 + [(1 - ts) ** 1] * 3, 1)
interp = F.project(alph * x0[None] + (1 - alph) * target[None])  # I_t towards "network", shown on the hull


def labels():
    V, _ = duo.pt(np.array([code.vertex(w) for w in words]))
    c = V.mean(0)
    for w, v in zip(words, V):
        d = (v - c) / (np.linalg.norm(v - c) or 1)
        sx.text(w, float(v[0] + 9 * d[0]), float(v[1] + 9 * d[1] + 3), 6.5, t.ink if w == "network" else t.soft,
                anchor="center")


def interpolant():
    k = int(np.clip(np.searchsorted(ts, tcur()), 1, len(ts)))
    Q, _ = duo.pt(interp[:k])
    sx.poly(Q, stroke=t.lilac, width=1.3, fill=None, opacity=85)
    sx.dots(Q[-1:], 2.8, t.lilac)
    for tk, col in zip(F.commit_times(), (t.violet, t.sky)):
        if tcur() >= tk:
            j = int(np.searchsorted(ts, tk))
            sx.dots(duo.pt(interp[j:j + 1])[0], 3.4, col)


def axes():
    sx.text("t", PC.x0 + PC.w + 6, PC.y0 + PC.h + 3, 7, t.soft)
    sx.text("H / log v", PC.x0, PC.y0 - 6, 7, t.soft)
    sx.text("cluster", PC.x0 + 4, PC.y0 + PC.h + 13, 7, t.violet)
    sx.text("word", PC.x0 + 50, PC.y0 + PC.h + 13, 7, t.sky)


sx.background(t.bg)
sx.add(dirichlet, T)
sx.wait(0.5)
sx.play(alpha.to([1.0, 1.0, 1.0]), duration=2.0, ease="in_out")
sx.play(alpha.to([0.45, 0.45, 0.45]), duration=2.0, ease="in_out")
sx.wait(0.3)
sx.play(sx.FadeOut(dirichlet), sx.FadeIn(geodesics), duration=0.6)
sx.play(bend.to(1.0), duration=2.0, ease="in_out")
sx.play(show.to(1.0), duration=0.6)
sx.play(move.to(1.0), duration=2.5, ease="in_out")
sx.wait(0.4)
sx.play(sx.FadeOut(geodesics), sx.FadeOut(T), duration=0.6)

read_p, read_d = view_p.readout(372, 222), view_d.readout(338, 196)
sx.play(sx.FadeIn(prism), sx.FadeIn(view_p), sx.FadeIn(read_p), duration=0.6)
sx.play(view_p.run(1.3), prism.turn(25), duration=6.0, ease="linear")
sx.wait(0.6)
sx.play(sx.FadeOut(prism), sx.FadeOut(view_p), sx.FadeOut(read_p), duration=0.6)

sx.play(*(sx.FadeIn(f) for f in (duo, labels, view_d, commit, axes, read_d)), duration=0.6)
sx.play(view_d.run(1.3), duo.turn(30), duration=8.0, ease="linear")
sx.add(interpolant)
sx.play(tcur.to(0.999), duration=4.0, ease="in_out")
sx.wait(1.5)
sx.Anim("flagship_dartmouth", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline
