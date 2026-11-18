import splinx.math as sm
from splinx import draw as sx

# a phase portrait: every point coloured by the argument of f(z), with a conic-gradient key that reads it back
f = lambda z: (z ** 3 - 1) / (z ** 2 + 0.6j)
t = sm.math_theme()
with sx.doc("colour-and-look-phase-portrait", 480, 270):
    sx.background(t.bg)
    P = sx.Plot(0, 0, 330, 270, (-1.8, 1.8), (-1.473, 1.473))
    sm.domain_color(P, f, modulus="lines")
    # the key: arg f = 0 to the right, growing counter-clockwise
    sm.phase_wheel(405, 118, 48, hole=20)
    for k, (label, anchor) in enumerate([("$0$", "left"), (r"$\pi/2$", "center"), (r"$\pi$", "right"), (r"$-\pi/2$", "center")]):
        c, s_ = [(1, 0), (0, -1), (-1, 0), (0, 1)][k]               # page y points down
        sx.line(405 + 50 * c, 118 + 50 * s_, 405 + 55 * c, 118 + 55 * s_, stroke=t.ink, width=0.9)
        x, y = 405 + 62 * c, 118 + 62 * s_ + (4 if s_ == 0 else (-4 if s_ < 0 else 12))
        sx.tex(label, x, y, 10, t.ink, anchor=anchor)
    sx.tex(r"$\arg f(z)$", 405, 222, 11, t.ink, anchor="center")
