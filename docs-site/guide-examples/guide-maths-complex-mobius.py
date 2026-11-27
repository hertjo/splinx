import os

from splinx import draw as sx
import splinx.math as sm

# The Möbius map (z - a)/(1 - conj(a) z), which turns the unit disc onto itself, natively, with a going once round the
# circle |a| = 1/2 (its two numbers a and aIm driven by expressions). Left: its domain colouring, the zero a ringed and
# the pole 1/conj(a) crossed, phase lines every 60°; right: a grid of the same window flowing with it.
F = "(z - a) / (1 - conj(a) * z)"
with sx.doc("guide-maths-complex-mobius", 960, 540):
    sx.rect(0, 0, 960, 540, fill="#08072A", stroke=None)
    left = sx.Plot(30, 70, 420, 420, (-2, 2), (-2, 2))
    right = sx.Plot(510, 70, 420, 420, (-2, 2), (-2, 2))
    d = sm.live_domain(left, F, a=0.5, marks=True, phase_lines=6)
    g = sm.conformal_grid(right, F, a=0.5, step=0.25, minor=1, line_width=1.1)
    for obj in (d, g):
        obj.expression("a", "0.5 * cos(tau * t / 8)")
        obj.expression("a_im", "0.5 * sin(tau * t / 8)")
    for P in (left, right):
        sx.circle(P.x0 + P.w / 2, P.y0 + P.h / 2, P.w / 4, fill=None, stroke="#ECE9FF", width=1.4, dash=[5, 4])
    s = sx.session()
    s.ex("anim.settings", duration=8, fps=30)
    s.ex("anim.export", path=os.path.join(sx.OUT, "guide-maths-complex-mobius.mp4"), scale=2, audio=False)
