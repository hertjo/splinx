"""A Venn diagram laid out automatically: Penrose-style diagrams in Splinx (sx.Penrose): declare what is there and how it relates, and the optimiser finds the
layout. Three sets where B ⊂ A and A ∩ C = ∅ settle into place from a random start (the optimiser's own path, played
back), then glide to other valid layouts (other seeds), every frame on the way keeping the constraints.

Run from the app's Script panel to watch it on the timeline, or: python examples/diagram/penrose_basics.py (writes figs/*.mp4).
"""
from splinx import draw as sx
import splinx.math as sm

W, H = 960, 540
th = sm.math_theme()

# ---------------------------------------------------------------- sets
V = sx.Penrose(560, 420, x=360, y=70, seed=4)
U = V.rect(center=(640, 280), width=540, height=400, fill=None, stroke=th.major, stroke_width=1.2, radius=14)
A = V.circle(fill=th.sky, opacity=28, stroke=th.sky, stroke_width=1.6)
B = V.circle(fill=th.violet, opacity=40, stroke="#9A93F5", stroke_width=1.6)
C = V.circle(fill="#2FD3C9", opacity=28, stroke="#2FD3C9", stroke_width=1.6)
for X in (A, B, C):
    V.ensure("contains", U, X, 14)
V.ensure("contains", A, B, 10)
V.ensure("disjoint", A, C, 18)
V.ensure("minSize", B, 30)
V.ensure("minSize", C, 34)
V.ensure("smallerThan", B, A, 0.55)
V.ensure("maxSize", A, 150)
labels = [V.equation(r"$A$", size=24), V.equation(r"$B$", size=22), V.equation(r"$C$", size=24)]
V.ensure("contains", A, labels[0], 4)
V.ensure("disjoint", labels[0], B, 8)
V.ensure("contains", B, labels[1], 4)
V.ensure("contains", C, labels[2], 4)
V.encourage("near", labels[0], A, 22, weight=0.05)
V.encourage("sameCenter", labels[1], B, weight=0.05)
V.encourage("sameCenter", labels[2], C, weight=0.05)
LAYOUTS = V.variations(3, seed=4)
V.use(LAYOUTS[0])
settle = sx.Value(0.0)
glide = sx.Value(0.0)


def sets():
    g = glide()
    if g <= 0:
        V.settle(settle())
        return
    i = min(int(g), len(LAYOUTS) - 2)
    k = g - i
    V.between(LAYOUTS[i], LAYOUTS[i + 1], k * k * (3 - 2 * k))


def sets_text():
    sx.text("sets", 40, 70, 24, th.ink)
    sx.text("B ⊂ A,  A ∩ C = ∅", 40, 104, 16, th.sky)
    sx.text('D.ensure("contains", A, B, 10)', 40, 150, 12, th.soft)
    sx.text('D.ensure("disjoint", A, C, 18)', 40, 170, 12, th.soft)
    sx.text("the optimiser finds the layout;", 40, 210, 13, th.soft)
    sx.text("another seed, another valid one", 40, 230, 13, th.soft)


sx.background(th.bg)
sx.add(sets_text, sets)
sx.play(settle.to(1.0), duration=3, ease="out_cubic", label="settle")
sx.wait(1)
sx.play(glide.to(1.0), duration=2, ease="linear", label="another layout")
sx.wait(0.8)
sx.play(glide.to(2.0), duration=2, ease="linear", label="and another")
sx.wait(1)
sx.Anim("penrose_basics", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline
