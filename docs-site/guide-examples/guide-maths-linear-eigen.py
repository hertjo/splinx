import os

from splinx import draw as sx
import splinx.math as sm

# Eigenvectors natively: the symmetric M = [[2, 1], [1, 2]] reached on the straight path from I. The grid leans and
# stretches, but every vector on the lines y = x and y = -x stays on its line: the eigenvectors (lilac) only grow,
# by 3 along y = x and not at all along y = -x. The eigenlines glow with their λ.
W, H = 960, 540
with sx.doc("guide-maths-linear-eigen", W, H):
    sx.rect(0, 0, W, H, fill="#08072A", stroke=None)
    P = sx.Plot(0, 0, W, H, (-6.4, 6.4), (-3.6, 3.6))
    L = sm.linear_plane(P, [[2, 1], [1, 2]], t=0, path="linear", eigen=True, label_size=15, line_width=1.2,
                        arrow_width=2.6)
    L.key("t", 0.6, 0.0, ease="smooth")
    L.key("t", 3.2, 1.0)
    L.key("t", 4.6, 1.0, ease="smooth")
    L.key("t", 7.2, 0.0)
    s = sx.session()
    s.ex("anim.settings", duration=7.8, fps=30)
    s.ex("anim.export", path=os.path.join(sx.OUT, "guide-maths-linear-eigen.mp4"), scale=2, audio=False)
