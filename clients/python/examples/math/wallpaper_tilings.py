"""Wallpaper groups: one small motif (a flag, with no symmetry of its own) repeated by a plane symmetry group. The
pattern grows from the centre, then the group changes: p1, p2, pg, p4, p4m, p3, p6, p6m. Copies a reflection made
are violet, the rest sky.

Run from the app's Script panel to watch it on the timeline, or: python examples/math/wallpaper_tilings.py (writes figs/*.mp4).
"""
import numpy as np
from splinx import draw as sx
import splinx.math as sm

W, H = 960, 540
t = sm.math_theme()
FLAG = np.array([(0.06, 0.02), (0.1, 0.02), (0.1, 0.24), (0.3, 0.3), (0.1, 0.36), (0.1, 0.44), (0.06, 0.44)])
GROUPS = ["p1", "p2", "pg", "p4", "p4m", "p3", "p6", "p6m"]
which = sx.Value(0.0)
grow = sx.Value(0.0)
SCALE, C = 74.0, np.array([560.0, 270.0])


def handed(P):  # +1 counter-clockwise (like the motif), −1 mirrored
    return np.sign(np.sum(P[:, 0] * np.roll(P[:, 1], -1) - np.roll(P[:, 0], -1) * P[:, 1]))


def tiling():
    name = GROUPS[min(int(which()), len(GROUPS) - 1)]
    tiles = sm.wallpaper(name, FLAG, (8, 6))
    mid = np.mean([p.mean(0) for p in tiles], axis=0)
    rmax = 4.6 * grow()
    keep = handed(FLAG)
    for P in tiles:
        c = P.mean(0) - mid
        if np.hypot(*c) > rmax:
            continue
        Q = np.c_[C[0] + SCALE * (P[:, 0] - mid[0]), C[1] - SCALE * (P[:, 1] - mid[1])]
        if Q[:, 0].max() < 330 or Q[:, 0].min() > W or Q[:, 1].max() < 0 or Q[:, 1].min() > H:
            continue
        sx.poly(Q, True, fill=t.sky if handed(P) == keep else t.violet, stroke=None, opacity=92)
    sx.rect(0, 0, 330, H, fill=t.bg, stroke=None)
    sx.tex(r"\text{wallpaper group}", 40, 90, 22, t.ink)
    sx.text(name, 42, 150, 44, t.sky)
    sx.text("violet: mirrored copies", 42, 200, 13, t.soft)


sx.background(t.bg)
sx.add(tiling)
sx.play(grow.to(1.0), duration=3, label="grow")
for k in range(1, len(GROUPS)):
    sx.wait(0.9)
    sx.play(which.to(float(k)), duration=0.01, label=GROUPS[k])
sx.wait(1.5)
sx.Anim("wallpaper_tilings", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
