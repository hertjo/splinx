import os

from splinx import draw as sx
import splinx.math as sm

# The Riemann zeta function natively: z = t + iσ is mapped to s = σ + it (so Im s runs to the right), coloured by the
# phase of ζ(s) with a ring at every doubling of |ζ| and its zeros and pole marked. The view zooms with an even speed
# from -1 ≤ t ≤ 25 (σ from -6.8 to 7.8: the pole at 1, the trivial zeros at -2, -4, -6 and the first two zeros on
# the critical line) down to the first zero at 1/2 + 14.13i, and back out.
F = "zeta(i * conj(z))"       # z = t + iσ  →  s = σ + i t
with sx.doc("guide-maths-complex-zeta", 960, 540):
    d = sm.live_domain((0, 0, 960, 540), F, cx=12, cy=0.5, span=26, marks=True, strength=0.45, line_width=1.3)
    # an even zoom: the width shrinks by the same factor every moment; the centre moves so the zero stays put on screen
    u = "u = ease(t, 0.5, 4.5, 0, 1) - ease(t, 6.5, 9.5, 0, 1)\n"
    d.expression("span", u + "26 * (3.2 / 26) ** u")
    d.expression("cx", u + "w = 26 * (3.2 / 26) ** u\n12 + (14.134725 - 12) * (26 - w) / (26 - 3.2)")
    s = sx.session()
    s.ex("anim.settings", duration=10, fps=30)
    s.ex("anim.export", path=os.path.join(sx.OUT, "guide-maths-complex-zeta.mp4"), scale=2, audio=False)
