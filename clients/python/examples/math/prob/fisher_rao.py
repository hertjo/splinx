"""The simplex has more than one geometry. The ternary grid bends into the Fisher–Rao grid (geodesics, evenly spaced
in Fisher–Rao distance), then two distributions are joined twice: by the straight mixture path (1 − t)p + tq (soft,
which is also a W₁ geodesic) and by the Fisher–Rao geodesic (sky), which bows towards the centre. On the right the
square-root map lifts the simplex onto an octant of the sphere: the Fisher–Rao geodesic is a great-circle arc
(distance 2 × angle), the Hellinger distance the chord.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/prob/fisher_rao.py
(writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

W, H = 480, 270
t = sm.math_theme()
T = sp.Ternary(165, 152, 236, labels=("$e_1$", "$e_2$", "$e_3$"), grid=0)
V = sp.View3(385, 150, 78, az=35, el=28, camera=True)
p, q = np.array([0.70, 0.28, 0.02]), np.array([0.02, 0.28, 0.70])
bend, show, move = sx.Value(0.0), sx.Value(0.0), sx.Value(0.0)
u = np.linspace(0, 1, 48)


def euclid_line(k, c):
    a, b = (k + 1) % 3, (k + 2) % 3
    A, B = np.zeros(3), np.zeros(3)
    A[k] = B[k] = c
    A[a] = B[b] = 1 - c
    return A + (B - A) * u[:, None]


n = 6
pairs = []
for k in range(3):
    for i in range(1, n):
        th = i * np.pi / (2 * n)
        A, B = np.zeros(3), np.zeros(3)
        A[k] = B[k] = np.cos(th) ** 2
        A[(k + 1) % 3] = B[(k + 2) % 3] = np.sin(th) ** 2
        pairs.append((euclid_line(k, 1 - i / n), sp.fisher_rao_geodesic(A, B, u)))


def grid():
    b = bend()
    sx.multi([T.pt((1 - b) * e + b * f) for e, f in pairs], stroke=t.major, width=0.7, fill=None)


def paths():
    s = show()
    if s <= 0:
        return
    straight = p + (q - p) * u[:, None]
    fr = sp.fisher_rao_geodesic(p, q, u)
    T.curve(straight, color=t.soft, width=1.4, dash=[4, 3], opacity=100 * s)
    T.curve(fr, color=t.sky, width=2.0, opacity=100 * s)
    m = move()
    T.points(np.array([p + (q - p) * m]), r=3.2, color=t.soft)
    T.points(sp.fisher_rao_geodesic(p, q, np.array([m])), r=3.4, color=t.sky)
    T.points(np.array([p, q]), r=3.0, color=t.ink)


def octant():
    a = np.linspace(0, np.pi / 2, 40)
    arcs = [np.c_[np.cos(a), np.sin(a), 0 * a], np.c_[0 * a, np.cos(a), np.sin(a)], np.c_[np.sin(a), 0 * a, np.cos(a)]]
    sx.multi([V.proj(c)[0] for c in arcs], stroke=t.soft, width=1.0, fill=None)
    sx.multi([V.proj(sp.sqrt_lift(f))[0] for _, f in pairs], stroke=t.major, width=0.6, fill=None, opacity=80 * bend())
    s = show()
    if s > 0:
        lp, lq = sp.sqrt_lift(p), sp.sqrt_lift(q)
        arc = sp.sqrt_lift(sp.fisher_rao_geodesic(p, q, u))
        sx.poly(V.proj(arc)[0], stroke=t.sky, width=2.0, fill=None, opacity=100 * s)
        sx.poly(V.proj(np.array([lp, lq]))[0], stroke=t.soft, width=1.2, fill=None, dash=[3, 2.5], opacity=100 * s)
        sx.dots(V.proj(np.array([lp, lq]))[0], 2.8, t.ink)
        m = move()
        sx.dots(V.proj(sp.sqrt_lift(sp.fisher_rao_geodesic(p, q, np.array([m]))))[0], 3.2, t.sky)


def readouts():
    if show() > 0.5:
        sx.tex(r"$d_{\mathrm{FR}}(p, q) = %.3f$" % sp.fisher_rao(p, q), 330, 238, 10, t.sky)
        sx.tex(r"$H(p, q) = %.3f$" % sp.hellinger(p, q), 330, 254, 10, t.soft)


sx.background(t.bg)
sx.add(grid, T, paths, octant, readouts)
sx.wait(0.6)
sx.play(bend.to(1.0), duration=2.5, ease="in_out")
sx.wait(0.3)
sx.play(show.to(1.0), duration=0.8)
sx.play(move.to(1.0), duration=3.0, ease="in_out")
sx.wait(0.4)
sx.play(move.to(0.0), duration=2.0, ease="in_out")
sx.wait(0.6)
sx.Anim("fisher_rao", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline
