"""Conformalized mean curvature flow (Kazhdan, Solomon & Ben-Chen 2012), computed on the Stanford bunny. Each step
moves the surface along its mean curvature, (M_t + h L) V' = M_t V, with the Laplacian kept from the bunny's own
shape: nothing pinches, and the bunny (its scan's holes closed) relaxes into a round sphere. The flow is conformal,
so it maps the bunny onto the sphere keeping angles: a checkerboard painted on the sphere, carried back as the flow
runs backwards, lands on the bunny with its squares still square (only their sizes change).

24 implicit steps, each a sparse solve on 35,000 vertices (native sparse Cholesky): about two seconds.
Run from the app's Script panel to watch it on the timeline, or: python examples/gp/curvature_flow.py (writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx
import splinx.math as sm

gp = sm.gp
W, H = 1100, 620
th = sm.math_theme()
V0, F0 = sm.stanford_bunny()
V0 = V0 @ np.array([[1, 0, 0], [0, 0, -1], [0, 1, 0]], float).T   # the scan is y-up; the scene is z-up
V, F, N_SCAN = gp.fill_holes(V0, F0)


@sx.cached
def flow(V, F):
    area = gp.mass(V, F).sum()
    snaps = gp.mean_curvature_flow(V, F, steps=24, h=0.05 * area)
    curv = [sm.smooth_values(X, F, sm.mean_curvature(X, F), 3) for X in snaps]
    return np.array(snaps), np.array(curv)


SNAPS, CURV = flow(V, F)
SCALE = float(np.percentile(np.abs(CURV[0]), 92))
CURV_COLORS = np.array([sm.curvature_colors(c, scale=SCALE) for c in CURV])
CHECKER = gp.checkerboard(gp.sphere_coordinates(SNAPS[-1]), cells=(18, 9))
spin, along, checker, back = (sx.Value(0.0) for _ in range(4))


def at(k):
    """Positions and curvature colours a share k (0 bunny … 1 sphere) along the flow; early steps given more time
    (the shape changes most at first)."""
    s = (1 - (1 - k) ** 2) * (len(SNAPS) - 1)
    i = min(int(s), len(SNAPS) - 2)
    f = s - i
    return SNAPS[i] * (1 - f) + SNAPS[i + 1] * f, CURV_COLORS[i] * (1 - f) + CURV_COLORS[i + 1] * f


def surface():
    k = along() if back() <= 0 else 1 - back()
    X, C = at(k)
    c = checker()
    if c > 0:
        C = C * (1 - c) + CHECKER * c
    S = sx.Scene3D(640, 600, ox=440, oy=10, camera=sx.orbit(spin(), az0=-70, el=14, zoom=1.25),
                   box=((-1, 1),) * 3, aspect=(1, 1, 1), fit="sphere")
    sm.draw_mesh(S, X - X.mean(0), F, colors=C, material="ceramic", name="flow", place=False)
    S.place("flow")


def text():
    sx.text("mean curvature flow, conformalized", 40, 70, 24, th.ink)
    sx.tex(r"$(M_t + h\,L_0)\,V_{t+1} = M_t\,V_t$", 40, 140, 24, th.sky)
    sx.text("each step: one sparse solve", 40, 172, 14, th.soft)
    if along() > 0:
        sx.text("the surface moves along its mean curvature;", 40, 236, 14, th.soft)
        sx.text("L kept from the bunny: nothing pinches", 40, 258, 14, th.soft)
    if checker() > 0:
        sx.text("a conformal map: angles kept,", 40, 322, 14, th.soft)
        sx.text("so squares on the sphere", 40, 344, 14, th.soft)
    if back() > 0:
        sx.text("stay square on the bunny", 40, 366, 14, th.soft)
    sx.text("35,000 vertices · 24 implicit steps", 40, 590, 12, th.soft)


sx.background(th.bg)
sx.add(text, surface)
sx.play(spin.to(0.2), duration=1.5, label="the bunny, coloured by mean curvature")
sx.play(along.to(1.0), spin.to(0.75), duration=6.0, ease="in_out_sine", label="flowing into a sphere")
sx.play(checker.to(1.0), spin.to(0.95), duration=1.5, label="a checkerboard on the sphere")
sx.play(back.to(1.0), spin.to(1.5), duration=6.0, ease="in_out_sine", label="carried back to the bunny")
sx.play(spin.to(1.85), duration=3.0, ease="linear", label="squares stay square")
sx.Anim("gp_curvature_flow", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
