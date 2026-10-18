"""Equation morphs, the classic three: python examples/morph_demo.py [out_dir] (default figs).

Each LaTeX label morphs glyph by glyph into the next: terms that keep their order stay together, terms that move fly
to their new places (on arcs, so they pass each other), new glyphs fade in, and an expansion copies terms out of the
original. Writes morph-demo.mp4 (and the frames as PDFs with --frames).
"""
import sys

from splinx import draw as sx

sx.OUT = sys.argv[1] if len(sys.argv) > 1 and not sys.argv[1].startswith("-") else "figs"
W, H = 480, 160


def label(latex, colors=None):
    return lambda: sx.tex(latex, W / 2, H / 2 + 10, 34, anchor="center", colors=colors)


steps = [
    (r"$a^2 + b^2 = c^2$", r"$c^2 = a^2 + b^2$", dict(arc=-60)),
    (r"$e^{i\pi} + 1 = 0$", r"$e^{i\pi} = -1$", dict(match={"+ 1": "-1"}, arc={"+ 1": 120, "*": 0})),
    (r"$(a + b)^2$", r"$a^2 + 2ab + b^2$", dict(arc=-30)),
]

sx.sequence(reset=True)
current = None
for k, (a, b, how) in enumerate(steps):
    A, B = label(a, {"c^2": "#0500b5"}), label(b, {"c^2": "#0500b5"})
    if current is None:
        sx.play(sx.Write(A), duration=1.5)
    else:
        sx.play(sx.CrossFade(current, A), duration=0.8)
    sx.wait(0.5)
    sx.play(sx.Transform(A, B, **how), duration=1.6)
    sx.play(sx.Circumscribe(B), duration=1.0)
    current = B

anim = sx.Anim("morph-demo", W, H)
anim.mp4(workers=4)
if "--frames" in sys.argv:
    anim.frames(workers=4)
