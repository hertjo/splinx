"""A derivation drawn per frame: 3x + 5 = 20 solved line under line, lined up on the equals sign. Each line is a copy
of the one above rewritten glyph by glyph, paired by the engine as its equation steps pair them: the + 5 crosses the
equals sign and turns into − 5, and the common factor 3 is struck out before the fraction closes up.

Run from the app's Script panel to watch it on the timeline, or: python examples/anim/derivation_steps.py
(writes figs/derivation_steps.mp4).
"""
from splinx import draw as sx

W, H = 480, 320
BG, INK, CLAY = "#F7F5F2", "#1F1F1F", "#E8590C"

D = sx.EquationSteps(
    [r"3x + 5 = 20", r"3x = 20 - 5", r"3x = 15", r"\frac{3x}{3} = \frac{15}{3}", r"x = 5"],
    W / 2, 64, 26, align="=",
    cancel={4: ["3", "{3}"]},   # the 3s of 3x/3 are struck out on the way into the last line
)
sx.background(BG)
D.play(duration=1.3, wait=0.6)
sx.wait(0.8)
sx.Anim("derivation_steps", W, H, fps=30).mp4(bg=BG)
