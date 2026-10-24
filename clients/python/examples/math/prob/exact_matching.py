"""Exact optimal matching, live: a Gaussian cloud (sky) matched to a ring (violet) by the cheapest permutation of
squared distances (the assignment problem, solved exactly with a dual certificate every time it changes). As the
ring turns and slides over the cloud the matching re-forms and the readout follows W₂.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/prob/exact_matching.py
(writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

W, H = 480, 270
t = sm.math_theme()
P = sx.Plot(0, 0, W, H, (-4.6, 4.6), (-2.6, 2.6))

src = sp.Cloud.gaussian(70, (-1.0, 0.0), 0.55, seed=2).x
ring = sp.Cloud.ring(70, 1.1, 0.05, seed=3).x
s, lines = sx.Value(0.0), sx.Value(0.0)
_cache = {}


def target():
    a = 1.6 * s()
    R = np.array([[np.cos(a), -np.sin(a)], [np.sin(a), np.cos(a)]])
    return ring @ R.T + [2.6 - 3.2 * s(), 0.35 * np.sin(np.pi * s())]


def matching(Y):
    key = round(s(), 4)
    if key not in _cache:
        _cache[key] = sp.ot_exact(src, Y)
    return _cache[key]


def scene():
    Y = target()
    plan = matching(Y)
    i, j, _ = plan.support()
    if lines() > 0:
        A, B = P.P(src[i, 0], src[i, 1]), P.P(Y[j, 0], Y[j, 1])
        sx.multi([[a, b] for a, b in zip(A, B)], stroke=t.soft, width=0.6, fill=None, opacity=70 * lines())
    sp.particles(P, src, r=2.1, color=t.sky)
    sp.particles(P, Y, r=2.1, color=t.violet)
    sx.decimal(plan.distance, 18, 30, 13, 3, t.ink, prefix=r"$W_2 = $")


sx.background(t.bg)
sx.add(scene)
sx.play(lines.to(1.0), duration=1.0)
sx.wait(0.4)
sx.play(s.to(1.0), duration=6.0, ease="in_out")
sx.wait(0.4)
sx.play(s.to(0.35), duration=3.0, ease="in_out")
sx.wait(0.6)
sx.Anim("exact_matching", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline
