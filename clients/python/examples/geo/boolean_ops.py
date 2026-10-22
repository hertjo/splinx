"""Boolean shape operations, live: three circles drift apart and together while their pairwise and triple
intersections are worked out again every frame (exact curves, by the engine's Pathfinder); a moon's phases are a
difference of two discs; then the union of the three turns into their triple intersection, and an exclusion.

Run from the app's Script panel to watch it on the timeline, or: python examples/geo/boolean_ops.py
(writes figs/*.mp4).
"""
import numpy as np
from splinx import draw as sx

W, H = 480, 270
BG, INK, SOFT, SKY, VIOLET, LILAC = "#08072A", "#ECE9FF", "#9C9AE8", "#1EAAF3", "#6B67EE", "#C9C6FF"
C, R = np.array([150.0, 140.0]), 52.0
spread = sx.Value(0.55)  # how far the circles stand from the centre, in radii
phase = sx.Value(-1.0)   # the moon's shadow, from one side (-1) across to the other (1)


def disc(k, **look):
    def draw():
        a = np.radians(90 + 120 * k)
        p = C + spread() * R * np.array([np.cos(a), -np.sin(a)])
        sx.circle(*p, R, **look)
    return draw


A, B, Cc = (disc(k, fill=None, stroke=SOFT, width=1.0) for k in range(3))
pairs = [sx.intersection(A, B, fill=VIOLET, stroke=None, opacity=55),
         sx.intersection(B, Cc, fill=VIOLET, stroke=None, opacity=55),
         sx.intersection(Cc, A, fill=VIOLET, stroke=None, opacity=55)]
core = sx.intersection(A, B, Cc, fill=SKY, stroke=None)
hull = sx.union(A, B, Cc, fill=None, stroke=INK, width=1.6)

MOON, MR = np.array([380.0, 120.0]), 44.0
moon = sx.difference(lambda: sx.circle(*MOON, MR),
                     lambda: sx.circle(MOON[0] + phase() * 2.1 * MR, MOON[1] - 6 * (1 - phase() ** 2), MR * 1.02),
                     fill=LILAC, stroke=None)


def labels():
    sx.text("intersections", 150, 250, 11, SOFT, anchor="center")
    sx.text("difference", 380, 250, 11, SOFT, anchor="center")


sx.background(BG)
sx.add(lambda: sx.text("boolean shapes", 20, 30, 15, INK, weight="semibold"), labels)
sx.add(lambda: sx.circle(*MOON, MR, fill="#14123F", stroke=None), moon)
sx.play(sx.Create(A), sx.Create(B), sx.Create(Cc), duration=1.2)
sx.add(*pairs, core, hull)
sx.play(spread.to(0.95), phase.to(-0.3), duration=2.0)
sx.play(spread.to(0.3), phase.to(0.4), duration=2.0)
sx.play(spread.to(0.6), phase.to(1.0), duration=1.6)
sx.wait(0.4)
lens = sx.intersection(A, B, Cc, fill=None, stroke=INK, width=1.6)
sx.play(sx.Transform(hull, lens), duration=1.6)
odd = sx.exclusion(A, B, Cc, fill=SKY, stroke=None, opacity=70)
sx.play(sx.FadeOut(core), *(sx.FadeOut(p) for p in pairs), sx.FadeIn(odd), duration=1.2)
sx.wait(1.2)
sx.Anim("boolean_ops", W, H, fps=30).mp4(bg=BG)   # from the app's Script panel: also its timeline
