# Examples for splinx.math.construct. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% Construction
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
W, H = 480, 270
P = sx.Plot(100, 10, 320, 250, (-2.4, 2.4), (-1.6, 2.15))
G = sm.Construction(P, scale=0.6)
x = sx.Value(-1.2)
A = G.point(-1.6, -1.0, "A")
B = G.point(1.6, -1.0, "B")
C = G.point(lambda: (x(), 1.5), "C", col=t.sky)               # a free point that moves when x does
tri = G.polygon(A, B, C, col=t.ink, w=1.2)
circ = G.circumcircle(A, B, C, col=t.violet)
O = G.circumcenter(A, B, C, "O", col=t.violet)
Hh = G.orthocenter(A, B, C, "H", col=t.lilac)
F = G.foot(C, G.line(A, B), "F")
alt = G.segment(C, F, col=t.lilac, dash=[4, 3])
sx.background(t.bg)
sx.add(circ, tri, alt, O, Hh, F, A, B, C)
sx.play(x.to(1.0), duration=2.6)                    # everything built from C follows
sx.Anim("math-construct-Construction", W, H, fps=20).mp4(scale=1.3, bg=t.bg)
