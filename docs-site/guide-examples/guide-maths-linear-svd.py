import os

from splinx import draw as sx
import splinx.math as sm

# The SVD, natively: the unit circle goes to an ellipse under M = [[1.5, 1], [0.5, 1]]. The dashed v₁, v₂ on the
# circle are the right singular vectors; they land on the ellipse's axes as σ₁u₁ and σ₂u₂ (sky, violet), and the
# labels read the singular values as the matrix grows from I.
W, H = 960, 540
with sx.doc("guide-maths-linear-svd", W, H):
    sx.rect(0, 0, W, H, fill="#08072A", stroke=None)
    P = sx.Plot(0, 0, W, H, (-4.27, 4.27), (-2.4, 2.4))
    L = sm.linear_plane(P, [[1.5, 1], [0.5, 1]], t=0, svd=True, cell=False, det=False, basis=False, label_size=16,
                        line_width=1.1, arrow_width=2.6)
    L.key("t", 0.6, 0.0, ease="smooth")
    L.key("t", 3.2, 1.0)
    L.key("t", 4.6, 1.0, ease="smooth")
    L.key("t", 7.2, 0.0)
    s = sx.session()
    s.ex("anim.settings", duration=7.8, fps=30)
    s.ex("anim.export", path=os.path.join(sx.OUT, "guide-maths-linear-svd.mp4"), scale=2, audio=False)
