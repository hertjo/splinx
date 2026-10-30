"""Morphs across dimensions: a contour diagram tilts up and grows into its surface (sx.lift); an icosahedron unfolds
hinge by hinge into its net and folds back (sm.unfold); the Stanford bunny relaxes into a blob and then a sphere
(sm.smoothing_flow, sm.match_shape); and one render dissolves into another (sx.dissolve).

Run from the app's Script panel to watch it on the timeline, or: python examples/anim/morphs_3d.py (writes figs/*.mp4).
"""
import numpy as np
from splinx import draw as sx
import splinx.math as sm

W, H = 960, 540
th = sm.math_theme()

# 1. a flat diagram: level curves of f over a grid, lifted by f itself
f = lambda x, y: np.exp(-((x - 0.3) ** 2 + y ** 2) * 1.6) - 0.7 * np.exp(-((x + 0.6) ** 2 + (y + 0.3) ** 2) * 3)  # noqa: E731
BOX = (330, 120, 300, 300)   # x, y, w, h on the page
page = lambda u, v: (BOX[0] + (u + 1) / 2 * BOX[2], BOX[1] + (1 - (v + 1) / 2) * BOX[3])  # noqa: E731
data = lambda px, py: ((px - BOX[0]) / BOX[2] * 2 - 1, 1 - (py - BOX[1]) / BOX[3] * 2)  # noqa: E731
lift_t = sx.Value(0.0)


def diagram():
    s = np.linspace(-1, 1, 61)
    for k, c in enumerate(np.linspace(-1, 1, 13)):
        for xs, ys in ((s, np.full_like(s, c)), (np.full_like(s, c), s)):
            sx.poly(np.c_[page(xs, ys)], stroke=th.ghost if k % 2 else th.major, width=0.8, fill=None)
    P = sx.Plot(*BOX, (-1, 1), (-1, 1))
    sm.level_sets(P, f, levels=list(np.linspace(-0.55, 0.9, 9)), width=1.8)


def lifted():
    sx.lift(diagram, lift_t(), tilt=60, turn=-30, heights=lambda px, py: 90 * f(*data(px, py)))


# 2. an icosahedron's net
IV, IF = sm.PLATONIC["icosahedron"]
ICO = sm.unfold(np.asarray(IV, float), np.asarray(IF), wave=0.8)
fold = sx.Value(0.0)

# 3. the bunny relaxing into a sphere
BV, BF = sm.stanford_bunny()
BV = BV @ np.array([[1, 0, 0], [0, 0, -1], [0, 1, 0]], float).T


@sx.cached
def relax(V, F):
    snaps = sm.smoothing_flow(V, F, iterations=240, keep=12)
    u = np.random.default_rng(1).normal(size=(6000, 3))
    sphere = u / np.linalg.norm(u, axis=1, keepdims=True) * 0.85 + snaps[-1].mean(0)
    return snaps, sm.match_shape(snaps[-1], sphere)


SNAPS, SPHERE = relax(BV, BF)
melt = sx.Value(0.0)


def solid_scene(spin=0.0):
    return sx.Scene3D(W, H, camera=sx.orbit(spin, az0=-100, el=14, zoom=1.35), box=((-1.2, 1.2),) * 3,
                      aspect=(1, 1, 1), fit="sphere", res=1.0)


def icosahedron():
    if fold() <= 0 and melt() > 0:
        return
    S = sx.Scene3D(W, H, camera=sx.orbit(0.1 * fold(), az0=-60, el=30, zoom=1.3), box=((-2.5, 2.5),) * 3,
                   aspect=(1, 1, 1), fit="sphere", res=1.0)
    P = ICO.at(fold())
    cols = np.repeat(np.array([[30, 170, 243], [107, 103, 238], [201, 198, 255]], float)[ICO.depth % 3], 3, 0)
    sm.draw_mesh(S, P, ICO.F, colors=cols, material="paper", place=True, name="ico")


def bunny():
    m = melt()
    if m <= 0:
        return
    S = solid_scene(0.15 * m)
    a = min(m / 0.75, 1.0) * (len(SNAPS) - 1)
    i = min(int(a), len(SNAPS) - 2)
    V = (1 - (a - i)) * SNAPS[i] + (a - i) * SNAPS[i + 1]
    if m > 0.75:
        k = (m - 0.75) / 0.25
        V = (1 - k) * V + k * SPHERE
    rgb = np.tile([201.0, 198.0, 255.0], (len(V), 1))
    sm.draw_mesh(S, V, BF, colors=rgb, material="ceramic", place=False)
    S.ambient_occlusion(radius=10, reach=0.12, strength=0.5)
    S.place("bunny")


stage = sx.Value(0.0)
CAPTIONS = ["sx.lift: a flat diagram rises into 3D", "sm.unfold: an icosahedron, hinge by hinge",
            "sm.smoothing_flow + sm.match_shape: bunny to sphere"]


def caption():
    k = int(round(stage()))
    sx.text("morphs across dimensions", 40, 60, 22, th.ink)
    sx.text(CAPTIONS[min(k, 2)], 40, 88, 14, th.sky)


def scene():
    if stage() < 0.5:
        lifted()
    elif stage() < 1.5:
        icosahedron()
    else:
        bunny()


sx.background(th.bg)
sx.add(scene, caption)
sx.wait(0.8)
sx.play(lift_t.to(1.0), duration=3.5, ease="smooth", label="lift")
sx.wait(0.8)
sx.play(lift_t.to(0.0), duration=1.5, ease="smooth")
sx.play(stage.to(1.0), duration=0.01)
sx.play(fold.to(1.0), duration=4, ease="smooth", label="unfold")
sx.wait(0.6)
sx.play(fold.to(0.0), duration=3, ease="smooth", label="fold back")
sx.play(stage.to(2.0), melt.to(0.001), duration=0.01)
sx.play(melt.to(1.0), duration=6, ease="smooth", label="relax")
sx.wait(1.0)
sx.Anim("morphs_3d", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
