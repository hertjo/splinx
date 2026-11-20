import cmath
import math

from splinx import draw as sx

# (a) A Step repeat (the engine's) whose step turns by 28° and shrinks by 0.88: its copies lie on the log spiral
# z(s) = f + a^s (z0 - f) about the step's fixed point f, drawn here from the formula through fractional s.
# (b) The same kind of trail with its copies keyed from 0.5 to 3.5: the last copy fades in by its fraction.
INK, DIM, BLUE, ORANGE, PALE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C", "#C9CDE4"

STEP, TURN, SHRINK = 42.0, 28.0, 0.88

with sx.doc("bg-repeat-steps", 700, 270):
    s = sx.session()
    sx.text("(a)", 20, 24, 13, INK)
    a = SHRINK * cmath.exp(-1j * math.radians(TURN))   # y points down: a turn counter-clockwise on the page
    f = complex(185, 128)
    c0 = f - STEP / (1 - a)                             # copy 0's centre, so that the fixed point lands at f
    # the spiral through every power of the step, s from -0.4 to 16
    pts = [f + a ** (k / 20) * (c0 - f) for k in range(-8, 321)]
    sx.poly([(p.real, p.imag) for p in pts], stroke=PALE, width=1.2, dash=[3, 3])
    sq = sx.rect(c0.real - 8, c0.imag - 8, 16, 16, radius=3, fill=BLUE, stroke=None)
    rep = s.ex("object.repeat.step", ids=[sq.id], copies=14, dx=STEP, rotate=TURN, scale=SHRINK)["id"]
    s.ex("select.set", ids=[rep])
    s.ex("object.repeat.options", startOpacity=100, endOpacity=35)
    sx.line(f.real - 6, f.imag, f.real + 6, f.imag, stroke=ORANGE, width=1.5)
    sx.line(f.real, f.imag - 6, f.real, f.imag + 6, stroke=ORANGE, width=1.5)
    sx.text("f", f.real + 7, f.imag - 6, 12, ORANGE)
    sx.text("copy 0", c0.real, c0.imag + 26, 10, DIM, anchor="center")
    sx.text("each copy: the last turned 28° and scaled 0.88", 30, 256, 10, DIM)

    sx.text("(b)", 360, 24, 13, INK)
    for row, copies in enumerate((0.5, 1.25, 2.0, 2.75, 3.5)):
        y = 52 + 44 * row
        dot = sx.circle(410, y, 10, fill=BLUE, stroke=None)
        r = s.ex("object.repeat.step", ids=[dot.id], copies=copies, dx=40)["id"]
        sx.text(f"copies {copies:g}", 590, y + 4, 11, DIM)
