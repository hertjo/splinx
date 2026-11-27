import os

from splinx import draw as sx
import splinx.math as sm

# The same rotation-scaling M = [[0.5, -1.5], [1.5, 0.5]] reached two ways, natively: left on the straight path
# (1 - t) I + t M, which shrinks the plane half way; right on the auto path, which here is the polar one: the plane
# turns by angle while the stretch grows, and the unit circle stays a circle all the way.
W, H = 960, 540
M = [[0.5, -1.5], [1.5, 0.5]]
with sx.doc("guide-maths-linear-paths", W, H):
    sx.rect(0, 0, W, H, fill="#08072A", stroke=None)
    planes = []
    for i, path in enumerate(("linear", "auto")):
        P = sx.Plot(20 + i * 470, 50, 450, 470, (-3.2, 3.2), (-3.34, 3.34))
        planes.append(sm.linear_plane(P, M, t=0, path=path, circle=True, label_size=14, line_width=1.1,
                                      arrow_width=2.4))
        sx.text("linear" if path == "linear" else "auto (polar)", 245 + i * 470, 36, 18, "#ECE9FF", anchor="center")
    for L in planes:
        L.key("t", 0.6, 0.0, ease="smooth")
        L.key("t", 3.4, 1.0)
        L.key("t", 4.6, 1.0, ease="smooth")
        L.key("t", 7.4, 0.0)
    s = sx.session()
    s.ex("anim.settings", duration=8, fps=30)
    s.ex("anim.export", path=os.path.join(sx.OUT, "guide-maths-linear-paths.mp4"), scale=2, audio=False)
