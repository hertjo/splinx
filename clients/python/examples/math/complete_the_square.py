"""Completing the square as equation steps on one live equation: x² + 6x = 7 becomes (x + 3)² = 16 and is solved.
The steps are recorded on the Timeline (equation.steps), so the document plays and exports without Python, and every
step can be retimed in the app. \\morphid names the parts that become each other when the left side folds into a
square; 7 + 9 is worked out to 16 and cross-fades.

Run: python examples/math/complete_the_square.py (writes figs/complete_the_square.mp4 and .splinx).
"""
import os

from splinx import draw as sx
from splinx.anim import persist as p

W, H = 640, 240
with p.Scene("complete_the_square", W, H, fps=30) as sc:
    sx.background("#F7F5F2")
    eq = sx.session().ex("equation.create", latex="x^2 + 6x = 7", x=W / 2, y=130, size=40, anchor="center",
                         color="#1F1F1F")["id"]
    sc.wait(0.8)
    sc.steps(eq, [
        r"\morphid{x}{x}^{\morphid{s}{2}} \morphid{p}{+} 6x + 9 = 7 + 9",
        {"latex": r"(\morphid{x}{x} \morphid{p}{+} 3)^{\morphid{s}{2}} = 16", "duration": 1.4},
        r"x + 3 = \pm 4",
        r"x = -3 \pm 4",
    ], duration=1.2, wait=1.0)
    sc.wait(1.2)
    os.makedirs("figs", exist_ok=True)
    sc.save(os.path.abspath("figs/complete_the_square.splinx"))
    sc.export(os.path.abspath("figs/complete_the_square.mp4"))
